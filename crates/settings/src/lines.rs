//! The file of the window manager, which is written from what somebody has chosen here.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::file::Settings;
use crate::lock::{LOCK_AFTER, SCREENS_OFF};
use crate::manager::*;
use crate::rest::{POWER_BUTTON, PowerButton, SLEEP_ON_BATTERY, SLEEP_PLUGGED_IN};
use crate::setting::Named;
use crate::table::STILL;

/// Those that the window manager has too, with their name there.
static SAME: [(&dyn Named, &str); 27] = [
    (&GAP, "gap"),
    (&CORNERS, "corners"),
    (&SHADOWS, "shadows"),
    (&SPACES, "workspaces"),
    (&REPEAT, "keyboard repeat"),
    (&DELAY, "keyboard delay"),
    (&NUMBERS, "keyboard numbers"),
    (&MOUSE_SPEED, "mouse speed"),
    (&MOUSE_EVEN, "mouse even"),
    (&MOUSE_NATURAL, "mouse natural"),
    (&MOUSE_LEFT_HANDED, "mouse left-handed"),
    (&MOUSE_SCROLL, "mouse scroll"),
    (&MOUSE_MIDDLE, "mouse middle"),
    (&TOUCHPAD_SPEED, "touchpad speed"),
    (&TOUCHPAD_NATURAL, "touchpad natural"),
    (&TOUCHPAD_LEFT_HANDED, "touchpad left-handed"),
    (&TOUCHPAD_SCROLL, "touchpad scroll"),
    (&TOUCHPAD_TAP, "touchpad tap"),
    (&TOUCHPAD_DRAG, "touchpad drag"),
    (&TOUCHPAD_TYPING, "touchpad typing"),
    (&POINTER_SIZE, "cursor size"),
    (&POINTER_THEME, "cursor theme"),
    (&SLOW, "slow keys"),
    (&BOUNCE, "bounce keys"),
    (&MOUSE_KEYS, "mouse keys"),
    (&REST_CLICK, "rest click"),
    (&REMEMBER, "remember"),
];

/// Keys and fingers that do something which the window manager does not know, or does without a desktop. Everybody can
/// write other lines for them. Music listens behind a locked screen and beside the open panel too, which closes with the
/// key that opens it.
const OF_OURS: [(&str, &str); 14] = [
    ("key alt+f2", "ask run"),
    ("key super+v", "ask clips"),
    ("key super+.", "ask emoji"),
    ("key ctrl+alt+delete", "ask leave"),
    ("key ctrl+shift+escape", "run plumora tasks"),
    ("key super+l", "run plumora lock"),
    ("key super+tab", "ask overview"),
    ("swipe 3 up", "ask overview open"),
    ("swipe 3 down", "ask overview close"),
    ("key super+a always", PANEL),
    ("key microphone-mute locked always", "run plumora microphone"),
    ("key play locked always", "run plumora play"),
    ("key play-next locked always", "run plumora next"),
    ("key play-previous locked always", "run plumora back"),
];

/// Opens and closes the control panel.
pub const PANEL: &str = "run plumora panel";
/// The microphones hear as long as somebody holds the key.
pub const TALK: &str = "run plumora microphone on";
const HUSH: &str = "run plumora microphone off";

/// Its file: the keys of ours, the lines that somebody has written for it, and below them what was chosen here,
/// because the last one counts.
/// What nobody has chosen here is left to those lines.
fn text(settings: &Settings, own: &str) -> String {
    let mut text = String::from("# Written by Plumora from its settings. A change in here does not stay.\n");
    for (what, does) in OF_OURS {
        text.push_str(&format!("{what} = {does}\n"));
    }
    let button = match settings.get(&POWER_BUTTON) {
        PowerButton::Asks => " = ask leave",
        PowerButton::Sleeps => " locked = run plumora leave sleep",
        PowerButton::Off => " = run plumora leave off",
        PowerButton::Nothing => " = none",
    };
    text.push_str(&format!("key XF86PowerOff{button}\n"));
    for (setting, does) in [
        (&LOCK_AFTER, "run plumora lock --away"),
        (&SCREENS_OFF, "screens off"),
        (&SLEEP_ON_BATTERY, "run plumora leave sleep --on-battery"),
        (&SLEEP_PLUGGED_IN, "run plumora leave sleep --plugged-in"),
    ] {
        let minutes = settings.get(setting);
        if minutes > 0 {
            text.push_str(&format!("away {minutes} minutes = {does}\n"));
        }
    }
    text.push_str(own);
    text.push('\n');
    let mut line = |name: &str, value: &str| {
        // Nothing that somebody chooses here can begin another line.
        let value: String = value.chars().filter(|sign| !sign.is_control()).collect();
        text.push_str(&format!("{name} = {value}\n"));
    };
    for (setting, name) in SAME {
        let is = settings.shown(setting);
        if is.to_string().trim() != setting.usual().to_string().trim() {
            line(name, is.as_str().unwrap_or(is.to_string().trim()));
        }
    }
    if settings.get(&FOLLOW) {
        line("focus", "pointer");
        line("focus raise", if settings.get(&RAISE) { "300" } else { "0" });
    }
    for (setting, usual, name, value) in [
        (&STILL, false, "animations", "no"),
        (&KEEP_LAYOUT, false, "keyboard remember", "window"),
        (&STICKY, false, "sticky keys", "yes"),
        (&MIDDLE_PASTE, true, "middle paste", "no"),
        (&HIDE_POINTER, false, "cursor hide typing", "yes"),
        (&TEARING, false, "tearing", "fullscreen"),
    ] {
        if settings.get(setting) != usual {
            line(name, value);
        }
    }
    for (setting, place) in [
        (&TOP_LEFT, "top-left"),
        (&TOP_RIGHT, "top-right"),
        (&BOTTOM_LEFT, "bottom-left"),
        (&BOTTOM_RIGHT, "bottom-right"),
    ] {
        let does = match settings.get(setting) {
            Corner::Nothing => continue,
            Corner::Desktop => "show-desktop",
            Corner::Next => "workspace next",
            Corner::Previous => "workspace previous",
            Corner::Overview => "ask overview",
        };
        line(&format!("corner {place}"), does);
    }
    for (screen, is) in settings.get(&SCREENS) {
        line(&format!("screen {screen}"), &is);
    }
    for (keys, does) in settings.get(&KEYS) {
        let always = if [PANEL, TALK].contains(&does.as_str()) { " always" } else { "" };
        line(&format!("key {keys}{always}"), &does);
        if does == TALK {
            line(&format!("key {keys} release always"), HUSH);
        }
    }
    let layouts = settings.get(&LAYOUTS);
    if !layouts.is_empty() {
        let parts: Vec<_> = layouts.iter().map(|name| name.split_once('(').unwrap_or((name, ""))).collect();
        let joined = |all: Vec<&str>| all.join(",");
        line("keyboard layout", &joined(parts.iter().map(|(layout, _)| layout.trim()).collect()));
        line("keyboard variant", &joined(parts.iter().map(|(_, variant)| variant.trim_end_matches(')')).collect()));
    }
    let caps = match settings.get(&CAPS) {
        Caps::Usual => return text,
        Caps::Escape => "caps:escape",
        Caps::Ctrl => "ctrl:nocaps",
        Caps::Nothing => "caps:none",
    };
    line("keyboard options", caps);
    text
}

/// Where people write lines for the window manager themselves. Those of the computer come first, and theirs count more.
pub fn own_lines() -> Vec<PathBuf> {
    let folder = Settings::place().ok().and_then(|place| Some(place.parent()?.parent()?.to_path_buf()));
    let own = folder.map(|folder| folder.join("luminus"));
    ["/etc/xdg/luminus".into()].into_iter().chain(own).map(|folder: PathBuf| folder.join("luminus.conf")).collect()
}

/// Writes the file for the window manager, if it has to be another one, and says where it is.
pub fn tell_manager(settings: &Settings) -> io::Result<PathBuf> {
    let folder = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let place = folder.ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?.join("plumora/luminus.conf");
    write(settings, &own_lines(), &place)?;
    Ok(place)
}

fn write(settings: &Settings, own: &[PathBuf], place: &Path) -> io::Result<()> {
    let own: Vec<String> = own.iter().filter_map(|file| fs::read_to_string(file).ok()).collect();
    let text = text(settings, &own.join("\n"));
    if fs::read_to_string(place).is_ok_and(|now| now == text) {
        return Ok(());
    }
    plumora_base::write_whole(place, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::{PANEL, SAME, text, write};
    use crate::Settings;

    #[test]
    fn the_window_manager_hears_only_what_somebody_has_chosen() {
        let usual = text(&Settings::default(), "gap = 3");
        assert!(usual.ends_with("\ngap = 3\n"), "{usual}");
        let mut settings = Settings::default();
        for (name, word) in [
            ("windows.gap", "20"),
            ("keyboard.one_by_one", "on"),
            ("mouse.paste", "off"),
            ("windows.follow", "on"),
            ("windows.top_left", "desktop"),
            ("keyboard.layouts", "us(dvorak), th"),
            ("keyboard.caps", "escape"),
            ("mouse.natural", "on"),
            ("screens.all", r#"["DP-1 = scale 1.5"]"#),
            ("keyboard.keys", r#"["super+b = run firefox --a=b"]"#),
            ("mouse.speed", "-30"),
            ("pointer.theme", "Ada\nend = rm"),
        ] {
            settings.set_typed(name, word).unwrap();
        }
        let text = text(&settings, "gap = 3");
        let lines: Vec<&str> = text.lines().skip_while(|line| *line != "gap = 3").skip(1).collect();
        assert!(text.contains("\nkey alt+f2 = ask run\n"));
        assert!(text.contains(
            "\naway 10 minutes = run plumora lock --away\naway 15 minutes = screens off\n\
                                away 20 minutes = run plumora leave sleep --on-battery\n"
        ));
        assert_eq!(
            lines,
            [
                "gap = 20",
                "mouse speed = -30",
                "mouse natural = true",
                "cursor theme = Adaend = rm",
                "focus = pointer",
                "focus raise = 0",
                "sticky keys = yes",
                "middle paste = no",
                "corner top-left = show-desktop",
                "screen DP-1 = scale 1.5",
                "key super+b = run firefox --a=b",
                "keyboard layout = us,th",
                "keyboard variant = dvorak,",
                "keyboard options = caps:escape",
            ]
        );
    }

    #[test]
    fn nothing_happens_when_nobody_is_there_if_somebody_wants_that() {
        let mut settings = Settings::default();
        settings.set_typed("lock.after", "0").unwrap();
        settings.set_typed("power.screens_off", "0").unwrap();
        settings.set_typed("power.sleep_on_battery", "0").unwrap();
        assert!(!text(&settings, "").contains("away"));
    }

    #[test]
    fn the_keys_of_the_desktop_give_way_to_those_of_a_person() {
        let folder = std::env::temp_dir().join(format!("plumora-lines-{}", std::process::id()));
        let (own, place) = (folder.join("own.conf"), folder.join("run/luminus.conf"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&own, "key play = run mine\n").unwrap();
        let mut settings = Settings::default();
        settings
            .set_typed(
                "keyboard.keys",
                r#"["super+a = none", "super+q = run plumora panel", "f9 = run plumora microphone on"]"#,
            )
            .unwrap();
        write(&settings, &[own], &place).unwrap();
        let text = std::fs::read_to_string(&place).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        let at = |line: &str| text.find(&format!("\n{line}\n")).unwrap_or_else(|| panic!("{line}: {text}"));
        assert!(at("key play locked always = run plumora play") < at("key play = run mine"));
        assert!(at(&format!("key super+a always = {PANEL}")) < at("key super+a = none"));
        at(&format!("key super+q always = {PANEL}"));
        assert!(
            at("key f9 always = run plumora microphone on") < at("key f9 release always = run plumora microphone off")
        );
    }

    #[test]
    fn every_one_is_a_setting() {
        assert!(SAME.iter().all(|(setting, _)| crate::called(setting.name()).is_some()));
    }
}
