//! The window manager: starting it, waiting for it, and passing on that the session is to end.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;

use rustix::process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// Where the programs of Plumora lie that nobody starts by hand.
const PROGRAMS: &str = "/usr/lib/plumora";

pub struct WindowManager {
    child: Child,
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

/// Starts it and waits until programs may come to it.
pub fn start() -> Result<WindowManager, String> {
    // Before there is a child, so that no signal goes by.
    let signals = Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(|error| format!("cannot hear signals: {error}"))?;
    let program = std::env::var_os("PLUMORA_PROGRAMS").map_or_else(|| PathBuf::from(PROGRAMS), PathBuf::from);
    let program = program.join("plumora-wm");
    // It says on its output that it is ready, and what it has to report on the other one.
    let mut child = Command::new(&program)
        .args(["--ready", "1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start {}: {error}", program.display()))?;
    pass_on(signals, &child)?;
    let output = child.stdout.take().expect("it was asked for");
    match read(output) {
        Some(places) => Ok(WindowManager { child, places }),
        None => {
            let _ = child.kill();
            let ended = child.wait().map_err(|error| format!("cannot wait for the window manager: {error}"))?;
            Err(format!("the window manager did not start: {ended}"))
        }
    }
}

impl WindowManager {
    pub fn places(&self) -> &Places {
        &self.places
    }

    pub fn wait(mut self) -> Result<(), String> {
        let ended = self.child.wait().map_err(|error| format!("cannot wait for the window manager: {error}"))?;
        if ended.success() { Ok(()) } else { Err(format!("the window manager has ended: {ended}")) }
    }
}

/// Whoever ends the session ends the window manager, and with it all windows.
fn pass_on(mut signals: Signals, child: &Child) -> Result<(), String> {
    // This stays with the program that it was made for, even when its number is given to another one.
    let manager = pidfd_open(Pid::from_child(child), PidfdFlags::empty())
        .map_err(|error| format!("cannot watch the window manager: {error}"))?;
    thread::spawn(move || {
        for _ in signals.forever() {
            // It has ended already if this does not work.
            let _ = pidfd_send_signal(&manager, Signal::TERM);
        }
    });
    Ok(())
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
