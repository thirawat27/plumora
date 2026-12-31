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
    socket: String,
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
    match socket(output) {
        Some(socket) => Ok(WindowManager { child, socket }),
        None => {
            let _ = child.kill();
            let ended = child.wait().map_err(|error| format!("cannot wait for the window manager: {error}"))?;
            Err(format!("the window manager did not start: {ended}"))
        }
    }
}

impl WindowManager {
    /// The name that programs need in `WAYLAND_DISPLAY`.
    pub fn socket(&self) -> &str {
        &self.socket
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

/// Reads the line with the name of the socket. There is none if the program ends before.
fn socket(mut output: impl Read) -> Option<String> {
    let mut line = String::new();
    output.read_to_string(&mut line).ok()?;
    let name = line.strip_suffix('\n')?;
    let plain = |sign: char| sign.is_ascii_alphanumeric() || sign == '-' || sign == '_';
    (!name.is_empty() && name.chars().all(plain)).then(|| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::socket;

    #[test]
    fn the_socket_is_one_plain_line() {
        assert_eq!(socket(&b"wayland-1\n"[..]).as_deref(), Some("wayland-1"));
        for wrong in ["", "\n", "wayland-1", "../other\n", "one\ntwo\n"] {
            assert_eq!(socket(wrong.as_bytes()), None, "{wrong:?}");
        }
    }
}
