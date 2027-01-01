//! The programs that make the desktop, beside the window manager. One that crashes comes back, and all of them can be
//! started anew without the windows noticing it.

use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;
use std::{io, thread};

use crate::door::Door;
use crate::kept::{Kept, Running};
use plumora_base::complain;
use plumora_base::place_of;

/// They show nothing. The first knows how everything is, and the other answers programs that ask for the screen.
const HIDDEN: [&str; 2] = ["plumora-daemon", "plumora-portal"];
/// In this order, so that the first window already has a title.
const SHOWN: [&str; 5] = ["plumora-frames", "plumora-desk", "plumora-bar", "plumora-menu", "plumora-ask"];

/// For the programs that start with the login: their icons need the bar.
const SETTLED: Duration = Duration::from_secs(2);

pub struct Companions(Vec<Arc<Kept>>);

/// `surroundings` is what they find the window manager with.
pub fn start(surroundings: &[(&'static str, String)], door: &Arc<Door>) -> Companions {
    let mut all = Vec::new();
    for name in HIDDEN {
        let mut command = Command::new(place_of(name));
        command.arg("--with-input").env_remove("DISPLAY").envs(surroundings.iter().cloned());
        all.push(Kept::start(name, move || run_with_session(&mut command)));
    }
    let mut startup = Command::new(place_of("plumora"));
    startup.args(["startup", "run"]).stdin(Stdio::null()).envs(surroundings.iter().cloned());
    thread::spawn(move || {
        thread::sleep(SETTLED);
        if let Err(error) = startup.status() {
            complain!("plumora-session: the programs of the login do not start: {error}");
        }
    });
    for name in SHOWN {
        let mut command = Command::new(place_of(name));
        // The connection is its input.
        command.env_remove("DISPLAY").envs(surroundings.iter().cloned()).env("WAYLAND_SOCKET", "0");
        let door = Arc::clone(door);
        all.push(Kept::start(name, move || {
            let child = command.stdin(door.connect()?).spawn()?;
            // Else the window manager would never hear that it has gone.
            command.stdin(Stdio::null());
            Ok(Running { child, input: None })
        }));
    }
    Companions(all)
}

impl Companions {
    /// Whether the process with this number is one of them.
    pub fn has(&self, number: u32) -> bool {
        self.0.iter().any(|one| one.is(number))
    }

    /// The window manager and all windows stay as they are.
    pub fn restart(&self) {
        self.0.iter().for_each(|one| one.restart());
    }
}

/// It ends when the session does, even when that crashes, because then nobody has the other side of its input.
fn run_with_session(command: &mut Command) -> io::Result<Running> {
    let (ours, its) = UnixStream::pair()?;
    let child = command.stdin(OwnedFd::from(its)).spawn()?;
    command.stdin(Stdio::null());
    Ok(Running { child, input: Some(ours) })
}
