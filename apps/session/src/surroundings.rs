//! What programs have to know about the session. The services of the person are told as well, so that those which show
//! something find it.

use std::io::ErrorKind;
use std::process::{Command, Stdio};

use plumora_base::complain;
use plumora_settings::{GUESTS, Settings};

use crate::language;
use crate::window_manager::Places;

const NAMES: [&str; 4] = ["WAYLAND_DISPLAY", "DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"];
/// Programs of Qt take the colors, the font and the icons of GTK then, and its window to choose files. Where that part of
/// Qt is not installed they look as usual. Whoever has set one of these knows better.
const QT: [&str; 2] = ["QT_QPA_PLATFORMTHEME", "QT_STYLE_OVERRIDE"];
const SYSTEMD: &str = "systemctl";

pub fn of(places: &Places) -> Vec<(&'static str, String)> {
    let values = [Some(places.wayland.as_str()), places.x11.as_deref(), Some("Plumora"), Some("wayland")];
    let session = NAMES.into_iter().zip(values).filter_map(|(name, value)| Some((name, value?.to_string())));
    let settings = Settings::place().ok().and_then(|place| Settings::load(&place).ok()).unwrap_or_default();
    let is_set = |name: &str| std::env::var_os(name).is_some_and(|is| !is.is_empty());
    let qt = (settings.get(&GUESTS) && !QT.iter().any(|name| is_set(name))).then(|| (QT[0], "gtk3".to_string()));
    session.chain(language::of(&settings)).chain(qt).collect()
}

pub fn tell(surroundings: &[(&'static str, String)]) {
    let set = surroundings.iter().map(|(name, value)| format!("{name}={value}"));
    ask(Command::new("dbus-update-activation-environment").arg("--systemd").args(set));
}

/// The next session may be another desktop.
pub fn forget() {
    ask(Command::new(SYSTEMD).args(["--user", "unset-environment"]).args(NAMES).arg(QT[0]));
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
