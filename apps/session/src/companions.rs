//! The programs that make the desktop, beside the window manager. One that crashes comes back.

use std::collections::VecDeque;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use std::{io, thread};

use crate::door::Door;
use plumora_base::complain;
use plumora_base::place_of;

/// Knows how everything is, and shows nothing.
const DAEMON: &str = "plumora-daemon";
/// In this order, so that the first window already has a title.
const SHOWN: [&str; 5] = ["plumora-frames", "plumora-desk", "plumora-bar", "plumora-menu", "plumora-ask"];

/// Before it is started again. A window manager that ends takes them along, and then so does the session.
const PAUSE: Duration = Duration::from_secs(1);

/// For the programs that start with the login: their icons need the bar.
const SETTLED: Duration = Duration::from_secs(2);

/// `surroundings` is what they find the window manager with.
pub fn start(surroundings: &[(&'static str, String)], door: Door) {
    let mut daemon = Command::new(place_of(DAEMON));
    daemon.arg("--with-input").env_remove("DISPLAY").envs(surroundings.iter().cloned());
    thread::spawn(move || keep(DAEMON, || run_with_session(&mut daemon)));
    let mut startup = Command::new(place_of("plumora"));
    startup.args(["startup", "run"]).stdin(Stdio::null()).envs(surroundings.iter().cloned());
    thread::spawn(move || {
        thread::sleep(SETTLED);
        if let Err(error) = startup.status() {
            complain!("plumora-session: the programs of the login do not start: {error}");
        }
    });
    let door = Arc::new(door);
    for name in SHOWN {
        let mut command = Command::new(place_of(name));
        // The connection is its input.
        command.env_remove("DISPLAY").envs(surroundings.iter().cloned()).env("WAYLAND_SOCKET", "0");
        let door = Arc::clone(&door);
        thread::spawn(move || keep(name, || command.stdin(door.connect()?).status()));
    }
}

/// It ends when the session does, even when that crashes, because then nobody has the other side of its input.
fn run_with_session(command: &mut Command) -> io::Result<ExitStatus> {
    let (_ours, its) = UnixStream::pair()?;
    command.stdin(OwnedFd::from(its)).status()
}

fn keep(name: &str, mut run: impl FnMut() -> io::Result<ExitStatus>) {
    let mut starts = Starts::default();
    while starts.may_start(Instant::now()) {
        match run() {
            // It wants to begin afresh, and nobody is to notice.
            Ok(ended) if ended.success() => continue,
            Ok(ended) => complain!("plumora-session: {name} has ended: {ended}"),
            Err(error) => {
                complain!("plumora-session: cannot start {name}: {error}");
                return;
            }
        }
        thread::sleep(PAUSE);
    }
    complain!("plumora-session: {name} ends again and again, and is left out");
}

/// When a program was started. One that never gets far must not keep the computer busy.
#[derive(Default)]
struct Starts(VecDeque<Instant>);

impl Starts {
    const MOST: usize = 5;
    const WITHIN: Duration = Duration::from_secs(60);

    fn may_start(&mut self, now: Instant) -> bool {
        self.0.retain(|start| now.duration_since(*start) < Self::WITHIN);
        self.0.push_back(now);
        self.0.len() <= Self::MOST
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Starts;

    #[test]
    fn a_program_that_ends_at_once_is_left_out() {
        let begin = Instant::now();
        let at = |seconds| begin + Duration::from_secs(seconds);
        let mut starts = Starts::default();
        assert!((0..5).all(|second| starts.may_start(at(second))));
        assert!(!starts.may_start(at(5)));
        let mut starts = Starts::default();
        assert!((0..50).all(|count| starts.may_start(at(count * 13))));
    }
}
