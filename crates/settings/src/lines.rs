//! The file of the window manager, which is written from what somebody has chosen here.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::file::Settings;
use crate::fingers::*;
use crate::kinds::Kind;
use crate::lock::{LOCK_AFTER, SCREENS_OFF};
use crate::manager::*;
use crate::rest::{AWAKE, POWER_BUTTON, PowerButton, SLEEP_ON_BATTERY, SLEEP_PLUGGED_IN};
use crate::setting::Named;
use crate::spaces::*;
use crate::table::{ACCENT, Accent, BLUR, SIMPLE, STILL, Simple};
use crate::titles::*;

/// Those that the window manager has too, with their name there.
static SAME: [(&dyn Named, &str); 41] = [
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
    (&MOUSE_ANGLE, "mouse angle"),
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
    (&MOUSE_KEYS_SPEED, "mouse keys speed"),
    (&TOUCHPAD_SCROLLS, "touchpad scroll way"),
    (&TOUCHPAD_CLICK, "touchpad click"),
    (&TOUCHPAD_ORDER, "touchpad tap order"),
    (&TOUCHPAD_LOCK, "touchpad drag lock"),
    (&TOUCHPAD_FINGERS, "touchpad drag fingers"),
    (&TOUCHPAD_REST, "touchpad rest"),
    (&TOUCHPAD_EVEN, "touchpad even"),
    (&MOUSE_BUTTON_LOCK, "mouse scroll lock"),
    (&HIDE_AFTER, "cursor hide"),
    (&REST_CLICK, "rest click"),
    (&REMEMBER, "remember"),
    (&ZOOM_STEP, "zoom step"),
    (&ZOOM_LENS, "zoom lens"),
    (&ZOOM_SMOOTH, "zoom smooth"),
];

/// Keys and fingers that do something which the window manager does not know, or does without a desktop. Everybody can
/// write other lines for them. Music listens behind a locked screen and beside the open panel too. That one and the
/// overview close with the keys that open them.
const OF_OURS: [(&str, &str); 27] = [
    ("key alt+f2", "ask run"),
    ("key super+v", "ask clips"),
    ("key super+.", "ask emoji"),
    ("key super+shift+s", "ask shelf"),
    ("key super+ctrl+space", "ask mend"),
    ("key super+shift+t", "ask reopen"),
    ("key ctrl+alt+delete", "ask leave"),
    ("key ctrl+shift+escape", "run plumora tasks"),
    ("key super+l", "run plumora lock"),
    ("key super+equal", "zoom in"),
    ("key super+minus", "zoom out"),
    ("key super+ctrl+return locked always", READ_ALOUD),
    ("key super+ctrl+o locked", KEYPAD),
    ("key print", "run plumora shot"),
    ("key shift+print", "ask shot screen"),
    ("key alt+print", "ask shot window"),
    ("key super+alt+r", RECORD),
    ("key super+alt+d", DRAW),
    ("key super+tab always", OVERVIEW),
    ("key XF86TouchpadToggle", "touchpad"),
    ("swipe 3 up", "ask overview open"),
    ("swipe 3 down", "ask overview close"),
    ("key super+a always", PANEL),
    ("key microphone-mute locked always", "run plumora microphone"),
    ("key play locked always", "run plumora play"),
    ("key play-next locked always", "run plumora next"),
    ("key play-previous locked always", "run plumora back"),
];

/// Opens and closes the overview.
pub const OVERVIEW: &str = "ask overview";

/// Begins and ends a video of the screen.
pub const RECORD: &str = "run plumora record";
/// Begins and ends drawing on the screen.
pub const DRAW: &str = "run plumora draw";

/// Opens and closes the control panel.
pub const PANEL: &str = "run plumora panel";
/// Begins or ends reading aloud, also behind the locked screens.
pub const READ_ALOUD: &str = "run plumora reader";
/// Opens and closes the keyboard on the screen.
pub const KEYPAD: &str = "run plumora keyboard";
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
        if minutes > 0 && !settings.get(&AWAKE) {
            text.push_str(&format!("away {minutes} minutes = {does}\n"));
        }
    }
    if let Some(place) = match settings.get(&PLACE) {
        Place::Middle => None,
        Place::Free => Some("free"),
        Place::Pointer => Some("pointer"),
    } {
        // One that comes alone goes where it was the last time, and rules of a person count more, as they come later.
        let but = if settings.get(&REMEMBER) { " and not alone" } else { "" };
        text.push_str(&format!("window * = if not dialog{but} then place {place}\n"));
    }
    text.push_str(own);
    text.push('\n');
    text + &chosen_lines(settings)
}

/// How windows, keyboards, mice, the pointer and the screens are to be, for its file. The login screen has these alone:
/// there is no desktop behind it that could do anything else.
pub fn chosen_lines(settings: &Settings) -> String {
    let mut text = String::new();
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
    if settings.get(&OWN_SPACES) {
        // The bar makes the others.
        line("workspaces", "1");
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
    // Of the area where a window would go. It lies on everything, so it is the one for dark surroundings.
    let hint = |accent: Accent| format!("#{:06x}", accent.colors()[1]);
    let color = hint(settings.get(&ACCENT));
    if color != hint(Accent::Purple) {
        line("hint color", &color);
    }
    // Otherwise it gives blur up by itself while the graphics card is too slow.
    if !settings.get(&BLUR) || settings.get(&SIMPLE) == Simple::On {
        line("blur", "no");
    }
    for (setting, place) in [
        (&TOP_LEFT, "top-left"),
        (&TOP_RIGHT, "top-right"),
        (&BOTTOM_LEFT, "bottom-left"),
        (&BOTTOM_RIGHT, "bottom-right"),
    ] {
        match settings.get(setting) {
            Does::Nothing => {}
            Does::Overview => line(&format!("corner {place}"), "ask overview"),
            does => line(&format!("corner {place}"), done(does)),
        }
    }
    for (fingers, all) in [3, 4].into_iter().zip(&SWIPES) {
        for (way, setting) in ["left", "right", "up", "down"].into_iter().zip(all) {
            let does = settings.get(setting);
            if does != setting.kind.usual() {
                line(&format!("swipe {fingers} {way}"), done(does));
            }
        }
    }
    if settings.get(&MOUSE_BUTTON) != Button::No {
        line("mouse scroll way", "button");
        line("mouse scroll button", settings.shown(&MOUSE_BUTTON).as_str().unwrap_or("usual"));
    }
    if settings.get(&STICKY_SHIFT) && !settings.get(&STICKY) {
        line("sticky keys", "shift");
    }
    for (pen, is) in settings.get(&PENS) {
        line(&format!("device {pen}"), &is);
    }
    for (setting, button) in [(&DOUBLE_CLICK, "double-left"), (&MIDDLE_CLICK, "middle"), (&RIGHT_CLICK, "right")] {
        let does = settings.get(setting);
        if does != setting.kind.usual() {
            line(&format!("mouse title {button}"), does.does());
        }
    }
    if settings.get(&WHEEL_ROLLS) {
        line("mouse title scroll-up", "roll");
        line("mouse title scroll-down", "unroll");
    }
    for (number, name) in settings.get(&SPACE_NAMES) {
        line(&format!("workspace {number}"), &name);
    }
    for (screen, is) in settings.get(&SCREENS) {
        line(&format!("screen {screen}"), &is);
    }
    for (keys, does) in settings.get(&KEYS) {
        // The overview and the panel keep the keyboard while they are open, and close with the same keys.
        let always = if [PANEL, OVERVIEW, TALK].contains(&does.as_str()) { " always" } else { "" };
        line(&format!("key {keys}{always}"), &does);
        if does == TALK {
            line(&format!("key {keys} release always"), HUSH);
        }
    }
    let (layouts, variants) = layouts(settings);
    if !layouts.is_empty() {
        line("keyboard layout", &layouts);
        line("keyboard variant", &variants);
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

/// The layouts of the keyboard and their variants, as XKB knows them. Empty when nobody has chosen any.
pub fn layouts(settings: &Settings) -> (String, String) {
    let layouts = settings.get(&LAYOUTS);
    let parts = layouts.iter().map(|name| name.split_once('(').unwrap_or((name, "")));
    let (layouts, variants): (Vec<_>, Vec<_>) =
        parts.map(|(layout, variant)| (layout.trim(), variant.trim_end_matches(')'))).unzip();
    (layouts.join(","), variants.join(","))
}

/// In the words of the window manager.
fn done(does: Does) -> &'static str {
    match does {
        Does::Nothing => "none",
        Does::Desktop => "show-desktop",
        Does::Next => "workspace next",
        Does::Previous => "workspace previous",
        Does::Overview => "ask overview open",
        Does::Leave => "ask overview close",
        Does::Arrange => "arrange next",
        Does::Fill => "maximize",
        Does::Start => "launcher",
    }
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
    fn a_computer_that_stays_awake_does_nothing_alone() {
        let text = text(&Settings::read("[power]\nawake = true\nsleep_plugged_in = 5"), "");
        assert!(!text.contains("\naway "), "{text}");
    }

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
            ("windows.top_right", "arrange"),
            ("touchpad.three_left", "nothing"),
            ("touchpad.three_up", "overview"),
            ("touchpad.four_up", "overview"),
            ("touchpad.drag_lock", "short"),
            ("touchpad.rest", "mouse"),
            ("mouse.scroll_button", "back"),
            ("mouse.scroll_lock", "on"),
            ("pointer.hide_after", "5"),
            ("keyboard.five_shifts", "on"),
            ("pen.all", r#"["Wacom Pen = screen DP-1, turn over"]"#),
            ("windows.double_click", "roll"),
            ("windows.right_click", "nothing"),
            ("windows.wheel_rolls", "on"),
            ("windows.space_names", r#"["2 = Mail", "4 = งาน = 1"]"#),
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
                "touchpad drag lock = short",
                "touchpad rest = mouse",
                "mouse scroll lock = true",
                "cursor hide = 5",
                "focus = pointer",
                "focus raise = 0",
                "sticky keys = yes",
                "middle paste = no",
                "corner top-left = show-desktop",
                "corner top-right = arrange next",
                "swipe 3 left = none",
                "swipe 4 up = ask overview open",
                "mouse scroll way = button",
                "mouse scroll button = back",
                "device Wacom Pen = screen DP-1, turn over",
                "mouse title double-left = if rolled then unroll else roll",
                "mouse title right = none",
                "mouse title scroll-up = roll",
                "mouse title scroll-down = unroll",
                "workspace 2 = Mail",
                "workspace 4 = งาน = 1",
                "screen DP-1 = scale 1.5",
                "key super+b = run firefox --a=b",
                "keyboard layout = us,th",
                "keyboard variant = dvorak,",
                "keyboard options = caps:escape",
            ]
        );
    }

    #[test]
    fn the_place_for_a_window_has_the_color_of_the_desktop() {
        let mut settings = Settings::default();
        assert!(!text(&settings, "").contains("hint color"));
        settings.set_typed("look.accent", "green").unwrap();
        assert!(text(&settings, "").contains("\nhint color = #48a062\n"));
    }

    #[test]
    fn nothing_is_blurred_for_those_who_want_it_solid_or_simple() {
        for (name, word, is) in [("look.blur", "off", true), ("look.simple", "on", true), ("look.simple", "off", false)]
        {
            let mut settings = Settings::default();
            settings.set_typed(name, word).unwrap();
            assert_eq!(text(&settings, "").contains("\nblur = no\n"), is, "{name} {word}");
        }
    }

    #[test]
    fn new_windows_open_where_somebody_wants_them_unless_they_have_a_place() {
        let mut settings = Settings::default();
        assert!(!text(&settings, "").contains("window *"));
        settings.set_typed("windows.place", "free").unwrap();
        let mine = "window foot = center";
        let all = text(&settings, mine);
        let rule = all.find("\nwindow * = if not dialog then place free\n").unwrap();
        assert!(rule < all.find(mine).unwrap());
        settings.set_typed("windows.remember", "on").unwrap();
        settings.set_typed("windows.place", "pointer").unwrap();
        assert!(text(&settings, "").contains("\nwindow * = if not dialog and not alone then place pointer\n"));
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
