//! What keys do: the usual ones of the window manager, and what somebody has chosen instead.

use plumora_look::settings::{DRAW, KEYPAD, PANEL, READ_ALOUD, RECORD, TALK};
use plumora_look::words::to_say;

/// Lines for the window manager: keys, and what they do.
pub type Lines = Vec<(String, String)>;

/// Behind keys that do something when they go up.
pub const LET_GO: &str = " release";

pub struct Usual {
    /// Empty if there are none.
    pub keys: &'static str,
    pub does: &'static str,
    pub name: &'static str,
}

const fn usual(keys: &'static str, does: &'static str, name: &'static str) -> Usual {
    Usual { keys, does, name }
}

/// Those that go without saying, such as the ones for louder and darker, are not among them.
pub const WINDOWS: &[Usual] = &[
    usual("alt+tab", "windows next", to_say("Next window")),
    usual("alt+shift+tab", "windows previous", to_say("Window before")),
    usual("alt+`", "windows same next", to_say("Next window of the same program")),
    usual("alt+f4", "close", to_say("Close the window")),
    usual("super+shift+t", "ask reopen", to_say("Open the closed window again")),
    usual("alt+space", "menu", to_say("Menu of the window")),
    usual("alt+f7", "move", to_say("Move with the arrows")),
    usual("alt+f8", "resize", to_say("Change the size with the arrows")),
    usual("super+left", "snap left", to_say("Left half")),
    usual("super+right", "snap right", to_say("Right half")),
    usual("super+up", "snap up", to_say("Upper half or whole screen")),
    usual("super+down", "snap down", to_say("Lower half or smaller")),
    usual("", "maximize", to_say("Fill the screen or not")),
    usual("", "fullscreen", to_say("Whole screen without bars")),
    usual("", "hide", to_say("Put the window away")),
    usual("super+d", "show-desktop", to_say("Show the desktop")),
    usual("super+ctrl+t", "on-top", to_say("Keep on top")),
    usual("super+ctrl+a", "everywhere", to_say("Show on all workspaces")),
    usual("super+t", "arrange next", to_say("Arrange the windows by themselves")),
    usual("super+w", "widen", to_say("Another width for a window side by side")),
    usual("super+f", "float", to_say("Let a window go free from the others")),
    usual("super+ctrl+up", "roll", to_say("Show only the title")),
    usual("super+ctrl+down", "unroll", to_say("Show the whole window again")),
    usual("super+g", "tabs", to_say("Put windows into tabs")),
    usual("super+alt+s", "aside", to_say("Put the window aside")),
    usual("super+s", "aside show", to_say("Show what was put aside")),
];

pub const PLACES: &[Usual] = &[
    usual("super+ctrl+left", "workspace previous", to_say("Workspace to the left")),
    usual("super+ctrl+right", "workspace next", to_say("Workspace to the right")),
    usual("super+ctrl+shift+left", "workspace take previous", to_say("Take the window to the left workspace")),
    usual("super+ctrl+shift+right", "workspace take next", to_say("Take the window to the right workspace")),
    usual("super+ctrl+d", "workspace add", to_say("New workspace")),
    usual("super+ctrl+f4", "workspace remove", to_say("Remove the workspace")),
    usual("super+`", "screen next", to_say("Next screen")),
    usual("super+o", "screen take next", to_say("Take the window to the next screen")),
];

pub const SYSTEM: &[Usual] = &[
    usual("super", "launcher", to_say("Start menu")),
    usual("super+return", "terminal", to_say("Terminal")),
    usual("super+space", "layout next", to_say("Next language of the keyboard")),
    usual("super+ctrl+space", "ask mend", to_say("Write marked text in the other keyboard layout")),
    usual("super+equal", "zoom in", to_say("Show a part of the screen larger")),
    usual("super+minus", "zoom out", to_say("Less large")),
    usual("print", "run plumora shot", to_say("Picture of the screen")),
    usual("shift+print", "ask shot screen", to_say("Picture of the whole screen, at once")),
    usual("alt+print", "ask shot window", to_say("Picture of the window, at once")),
    usual("super+alt+r", RECORD, to_say("Video of the screen: begin and end")),
    usual("super+alt+d", DRAW, to_say("Draw on the screen: begin and end")),
    usual("", "run plumora color", to_say("Copy a color from the screen")),
    usual("super+tab", "ask overview", to_say("Overview")),
    usual("", "ask sets", to_say("Sets of work")),
    usual("alt+f2", "ask run", to_say("Run a command")),
    usual("super+v", "ask clips", to_say("What you have copied")),
    usual("super+.", "ask emoji", to_say("Emoji")),
    usual("super+shift+s", "ask shelf", to_say("Shelf for files, pictures and texts")),
    usual("super+l", "run plumora lock", to_say("Lock the screens")),
    usual("ctrl+alt+delete", "ask leave", to_say("Log out or shut down")),
    usual("ctrl+shift+escape", "run plumora tasks", to_say("Task manager")),
    usual("super+a", PANEL, to_say("Control panel")),
    usual("", "run plumora microphone", to_say("Microphones off or on")),
    usual("super+ctrl+return", READ_ALOUD, to_say("Read the screen aloud")),
    usual("super+ctrl+o", KEYPAD, to_say("Keyboard on the screen")),
    usual("", TALK, to_say("Hold it to talk")),
];

/// Whether this page lists it with a name.
pub fn is_usual(does: &str) -> bool {
    all().any(|one| one.does == does)
}

/// The name of a usual key that this page does not list, but that does something as well.
const OTHERS: &[(&str, &str)] = &[
    ("super+shift+space", "layout previous"),
    ("alt+shift+`", "windows same previous"),
    ("super+j", "join"),
    ("super+page-down", "tab next"),
    ("super+page-up", "tab previous"),
    ("super+shift+o", "screen swap"),
    ("super+p", "stage"),
];

const NOTHING: &str = "none";

fn all() -> impl Iterator<Item = &'static Usual> {
    WINDOWS.iter().chain(PLACES).chain(SYSTEM)
}

/// The keys for this now. Nothing if somebody has taken them away.
pub fn keys_of<'a>(lines: &'a [(String, String)], one: &'a Usual) -> Option<&'a str> {
    let own = lines.iter().find(|(_, does)| does == one.does).map(|(keys, _)| keys.as_str());
    let is_free = || !one.keys.is_empty() && lines.iter().all(|(keys, _)| keys != one.keys);
    own.or_else(|| is_free().then_some(one.keys))
}

/// The name of what these keys do now, if that is something else than `but`.
pub fn taken(lines: &[(String, String)], keys: &str, but: &str) -> Option<String> {
    if let Some((_, does)) = lines.iter().find(|(known, _)| known == keys) {
        let name = all().find(|one| one.does == does).map_or(does.as_str(), |one| one.name);
        return (does != NOTHING && does != but).then(|| name.to_string());
    }
    let listed = all().find(|one| one.keys == keys).map(|one| (one.does, one.name));
    let other = || OTHERS.iter().find(|(known, _)| *known == keys).map(|(_, does)| (*does, *does));
    listed.or_else(other).filter(|(does, _)| *does != but).map(|(_, name)| name.to_string())
}

/// From now on these keys do it, and the ones before no longer.
pub fn give(lines: &mut Lines, one: &Usual, keys: &str) {
    lines.retain(|(known, does)| does != one.does && known != keys);
    if keys == one.keys {
        return;
    }
    if !one.keys.is_empty() && lines.iter().all(|(known, _)| known != one.keys) {
        lines.push((one.keys.into(), NOTHING.into()));
    }
    lines.push((keys.into(), one.does.into()));
}

/// No keys do it any more.
pub fn take_away(lines: &mut Lines, one: &Usual) {
    lines.retain(|(_, does)| does != one.does);
    if !one.keys.is_empty() && lines.iter().all(|(known, _)| known != one.keys) {
        lines.push((one.keys.into(), NOTHING.into()));
    }
}

/// Whether these can stand for something. A letter alone is for writing.
pub fn can_be(keys: &str) -> bool {
    let is_alone = !keys.trim_start_matches("shift+").contains('+');
    let name = keys.rsplit('+').next().unwrap_or(keys);
    let is_special = name.chars().count() > 1
        && !["return", "escape", "space", "tab", "backspace", "delete", "insert", "home", "end", "left", "right", "up"]
            .contains(&name)
        && !["down", "page-up", "page-down", "plus", "equal", "hash"].contains(&name);
    !is_alone || is_special
}

/// For people: `Super + Shift + ←`.
pub fn shown(keys: &str) -> String {
    let part = |part: &str| match part {
        "left" => "←".to_string(),
        "right" => "→".to_string(),
        "up" => "↑".to_string(),
        "down" => "↓".to_string(),
        "plus" => "+".to_string(),
        "equal" => "=".to_string(),
        "hash" => "#".to_string(),
        part => {
            let mut signs = part.chars();
            signs.next().map(|first| first.to_uppercase().chain(signs).collect()).unwrap_or_default()
        }
    };
    keys.split('+').map(part).collect::<Vec<_>>().join(" + ")
}

#[cfg(test)]
mod tests {
    use super::{Lines, WINDOWS, can_be, give, keys_of, shown, take_away, taken};

    fn lines(all: &[(&str, &str)]) -> Lines {
        all.iter().map(|(keys, does)| (keys.to_string(), does.to_string())).collect()
    }

    #[test]
    fn keys_go_from_one_to_another_and_back() {
        let close = WINDOWS.iter().find(|one| one.does == "close").unwrap();
        let desktop = WINDOWS.iter().find(|one| one.does == "show-desktop").unwrap();
        let mut now = lines(&[("super+b", "run firefox")]);
        assert_eq!(keys_of(&now, close), Some("alt+f4"));
        assert_eq!(taken(&now, "super+d", close.does).as_deref(), Some("Show the desktop"));
        assert_eq!(taken(&now, "super+q", close.does), None);
        give(&mut now, close, "super+d");
        assert_eq!(now, lines(&[("super+b", "run firefox"), ("alt+f4", "none"), ("super+d", "close")]));
        assert_eq!((keys_of(&now, close), keys_of(&now, desktop)), (Some("super+d"), None));
        assert_eq!(taken(&now, "alt+f4", ""), None);
        give(&mut now, desktop, "super+d");
        assert_eq!((keys_of(&now, close), keys_of(&now, desktop)), (None, Some("super+d")));
        give(&mut now, close, "alt+f4");
        assert_eq!(now, lines(&[("super+b", "run firefox")]));
        take_away(&mut now, close);
        assert_eq!(keys_of(&now, close), None);
    }

    #[test]
    fn letters_alone_stay_for_writing() {
        assert_eq!(["super+q", "F5", "print", "ctrl+left"].map(can_be), [true; 4]);
        assert_eq!(["q", "shift+q", "left", "return", "shift+tab"].map(can_be), [false; 5]);
        assert_eq!(shown("super+shift+left"), "Super + Shift + ←");
        assert_eq!(shown("alt+f4"), "Alt + F4");
    }
}
