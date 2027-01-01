//! The window manager: starting it, waiting for it, and passing on that the session is to end.

use std::ffi::OsStr;
use std::io;
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use plumora_base::manager::{ALL, CANNOT_DRAW, Places};
use plumora_base::{complain, place_of};
use plumora_settings::{Settings, spoken, tell_manager};

use crate::{margins, own_place};

pub struct WindowManager {
    child: Child,
    end: Arc<Mutex<End>>,
    places: Places,
}

/// Starts it and waits until programs may come to it. Those of the desktop come through `door`.
pub fn start(door: &OwnedFd) -> Result<WindowManager, String> {
    // Before there is a child, so that no signal goes by.
    let signals = Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(|error| format!("cannot hear signals: {error}"))?;
    let end = Arc::new(Mutex::new(End::default()));
    let asks = Arc::clone(&end);
    thread::spawn(move || pass_on(signals, &asks));
    let mut ended = None;
    for name in ALL {
        let mut child = begin(name, door)?;
        end.lock().unwrap_or_else(PoisonError::into_inner).belongs_to(&child)?;
        let output = child.stdout.take().expect("it was asked for");
        if let Some(places) = Places::read(output) {
            return Ok(WindowManager { child, end, places });
        }
        // One that cannot draw ends by itself, and any other one is of no use.
        let _ = child.kill();
        let how = child.wait().map_err(|error| format!("cannot wait for the window manager: {error}"))?;
        ended = Some(how);
        if how.code() != Some(CANNOT_DRAW) {
            break;
        }
    }
    let how = ended.map(|how| how.to_string()).unwrap_or_default();
    Err(format!("the window manager did not start: {how}"))
}

fn begin(name: &str, door: &OwnedFd) -> Result<Child, String> {
    let program = place_of(name);
    let said = |error| format!("cannot start {}: {error}", program.display());
    // Without a file for it, it takes its own.
    let settings = Settings::place().map_err(io::Error::other).and_then(|place| Settings::load(&place));
    let language = settings.as_ref().map(spoken).unwrap_or_default();
    let config = settings.and_then(|settings| tell_manager(&settings));
    let config =
        config.map_err(|error| complain!("plumora-session: the settings of the windows do not count: {error}"));
    // It says on its output that it is ready, and what it has to report on the other one. The socket is its input.
    Command::new(&program)
        .args(["--ready", "1", "--trusted", "0"])
        .args(config.iter().flat_map(|config| [OsStr::new("--config"), config.as_os_str()]))
        .envs(language)
        .envs(own_place::data())
        .envs(margins::config())
        .envs(own_place::devices())
        .stdin(door.try_clone().map_err(said)?)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(said)
}

impl WindowManager {
    pub fn places(&self) -> &Places {
        &self.places
    }

    /// Ends it, whenever that is called.
    pub fn end(&self) -> impl Fn() + Send + 'static {
        let end = Arc::clone(&self.end);
        move || end.lock().unwrap_or_else(PoisonError::into_inner).ask()
    }

    pub fn wait(mut self) -> Result<(), String> {
        let ended = self.child.wait().map_err(|error| format!("cannot wait for the window manager: {error}"))?;
        if ended.success() { Ok(()) } else { Err(format!("the window manager has ended: {ended}")) }
    }
}

/// Whoever ends the session ends the window manager, and with it all windows.
#[derive(Default)]
struct End {
    manager: Option<OwnedFd>,
    is_asked: bool,
}

impl End {
    fn belongs_to(&mut self, child: &Child) -> Result<(), String> {
        // This stays with the program that it was made for, even when its number is given to another one.
        let manager = pidfd_open(Pid::from_child(child), PidfdFlags::empty())
            .map_err(|error| format!("cannot watch the window manager: {error}"))?;
        self.manager = Some(manager);
        if self.is_asked {
            self.ask();
        }
        Ok(())
    }

    fn ask(&mut self) {
        self.is_asked = true;
        if let Some(manager) = &self.manager {
            // It has ended already if this does not work.
            let _ = pidfd_send_signal(manager, Signal::TERM);
        }
    }
}

fn pass_on(mut signals: Signals, end: &Mutex<End>) {
    for _ in signals.forever() {
        end.lock().unwrap_or_else(PoisonError::into_inner).ask();
    }
}
