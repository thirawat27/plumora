//! The window manager: starting it, waiting for it, and passing on that the session is to end.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use plumora_base::complain;
use plumora_base::place_of;
use plumora_settings::{Settings, tell_manager};

use crate::{language, own_place};

/// The second one needs no 3D, and has no blur.
const ALL: [&str; 2] = ["luminus", "luminus-plain"];
/// How a window manager ends that cannot draw on this computer.
const CANNOT_DRAW: i32 = 3;

pub struct WindowManager {
    child: Child,
    end: Arc<Mutex<End>>,
    places: Places,
}

/// Where programs find the window manager.
#[derive(Debug, PartialEq)]
pub struct Places {
    /// For `WAYLAND_DISPLAY`.
    pub wayland: String,
    /// For `DISPLAY`, if programs for X11 can be shown.
    pub x11: Option<String>,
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
        if let Some(places) = read(output) {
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
    let language = settings.as_ref().map(language::of).unwrap_or_default();
    let config = settings.and_then(|settings| tell_manager(&settings));
    let config =
        config.map_err(|error| complain!("plumora-session: the settings of the windows do not count: {error}"));
    // It says on its output that it is ready, and what it has to report on the other one. The socket is its input.
    Command::new(&program)
        .args(["--ready", "1", "--trusted", "0"])
        .args(config.iter().flat_map(|config| [OsStr::new("--config"), config.as_os_str()]))
        .envs(language)
        .envs(own_place::data())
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

/// Reads the two lines with the places. They are not there if the program ends before.
fn read(mut output: impl Read) -> Option<Places> {
    let mut lines = String::new();
    output.read_to_string(&mut lines).ok()?;
    let (wayland, x11) = lines.strip_suffix('\n')?.split_once('\n')?;
    let plain = |sign: char| sign.is_ascii_alphanumeric() || sign == '-' || sign == '_';
    if wayland.is_empty() || !wayland.chars().all(plain) {
        return None;
    }
    let x11 = match x11.strip_prefix(':') {
        Some(number) if !number.is_empty() && number.chars().all(|sign| sign.is_ascii_digit()) => Some(x11.to_string()),
        None if x11.is_empty() => None,
        _ => return None,
    };
    Some(Places { wayland: wayland.to_string(), x11 })
}

#[cfg(test)]
mod tests {
    use super::{Places, read};

    #[test]
    fn the_places_are_two_plain_lines() {
        let places = |x11: Option<&str>| Some(Places { wayland: "wayland-1".to_string(), x11: x11.map(String::from) });
        assert_eq!(read(&b"wayland-1\n:12\n"[..]), places(Some(":12")));
        assert_eq!(read(&b"wayland-1\n\n"[..]), places(None));
        for wrong in [
            "",
            "\n",
            "\n\n",
            "wayland-1\n",
            "wayland-1\n:1",
            "../other\n:1\n",
            "one\ntwo\n",
            "one\n:\n",
            "one\n:1\n:2\n",
        ] {
            assert_eq!(read(wrong.as_bytes()), None, "{wrong:?}");
        }
    }
}
