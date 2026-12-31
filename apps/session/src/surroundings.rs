//! What the services of the person are told about the session, so that those which show something find it.

use std::process::{Command, Stdio};

const NAMES: [&str; 3] = ["WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"];

pub fn tell(socket: &str) {
    let values = [socket, "Plumora", "wayland"];
    let set = NAMES.iter().zip(values).map(|(name, value)| format!("{name}={value}"));
    ask(Command::new("dbus-update-activation-environment").arg("--systemd").args(set));
}

/// The next session may be another desktop.
pub fn forget() {
    ask(Command::new("systemctl").args(["--user", "unset-environment"]).args(NAMES));
}

/// The desktop also works without this, only with fewer services.
fn ask(command: &mut Command) {
    let program = command.get_program().to_string_lossy().into_owned();
    match command.stdin(Stdio::null()).status() {
        Ok(ended) if ended.success() => {}
        Ok(ended) => eprintln!("plumora-session: {program}: {ended}"),
        Err(error) => eprintln!("plumora-session: cannot start {program}: {error}"),
    }
}
