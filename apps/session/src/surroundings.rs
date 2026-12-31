//! What programs have to know about the session. The services of the person are told as well, so that those which show
//! something find it.

use std::io::ErrorKind;
use std::process::{Command, Stdio};

use plumora_base::complain;
use plumora_settings::Settings;

use crate::language;
use crate::window_manager::Places;

const NAMES: [&str; 4] = ["WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"];
const SYSTEMD: &str = "systemctl";

pub fn of(places: &Places) -> Vec<(&'static str, String)> {
    let values = [Some(places.wayland.as_str()), places.x11.as_deref(), Some("Plumora"), Some("wayland")];
    let session = NAMES.into_iter().zip(values).filter_map(|(name, value)| Some((name, value?.to_string())));
    let settings = Settings::place().ok().and_then(|place| Settings::load(&place).ok()).unwrap_or_default();
    session.chain(language::of(&settings)).collect()
}

pub fn tell(surroundings: &[(&'static str, String)]) {
    let set = surroundings.iter().map(|(name, value)| format!("{name}={value}"));
    ask(Command::new("dbus-update-activation-environment").arg("--systemd").args(set));
}

/// The next session may be another desktop.
pub fn forget() {
    ask(Command::new(SYSTEMD).args(["--user", "unset-environment"]).args(NAMES));
}

/// The desktop also works without this, only with fewer services. Not every distribution has systemd, and there is nothing
/// to forget without it.
fn ask(command: &mut Command) {
    let program = command.get_program().to_string_lossy().into_owned();
    match command.stdin(Stdio::null()).status() {
        Ok(ended) if ended.success() => {}
        Ok(ended) => complain!("plumora-session: {program}: {ended}"),
        Err(error) if program == SYSTEMD && error.kind() == ErrorKind::NotFound => {}
        Err(error) => complain!("plumora-session: cannot start {program}: {error}"),
    }
}
