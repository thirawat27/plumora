//! Hands that know another desktop: its keys and its bars, all at once, and the way back.

use std::path::PathBuf;
use std::{env, fs, io};

use plumora_look::programs::home;
use plumora_look::settings::{BARS, BUTTONS, Bar, Edge, End, Hides, KEYS, Kind, Named, PANEL, Part, Settings};
use plumora_look::words::{Words, to_say};

use crate::keys::{Lines, PLACES, SYSTEM, Usual, WINDOWS, give, is_usual, keys_of};

pub struct Hand {
    pub name: &'static str,
    pub note: &'static str,
    /// What is done, and with which keys. All others are the usual ones, as far as they are free.
    keys: &'static [(&'static str, &'static str)],
    bars: fn() -> Vec<Bar>,
    end: End,
}

impl Hand {
    /// The names of other systems are the same in every language, and "Windows" is none of a window there.
    pub fn title(&self, words: &Words) -> String {
        if self.name == ARRANGING { words.say(self.name).to_string() } else { self.name.to_string() }
    }
}

const ARRANGING: &str = to_say("For arranging windows");

pub const HANDS: [Hand; 5] = [
    Hand {
        name: "Plumora",
        note: to_say("One bar at the bottom, and the usual keys"),
        keys: &[],
        bars: || vec![Bar::default()],
        end: End::Usual,
    },
    Hand {
        name: "Windows",
        note: to_say("One bar with the programs in its middle"),
        keys: &[("ask run", "super+r"), ("run plumora shot", "super+shift+s")],
        bars: || {
            let middle = vec![Part::Start, Part::Overview, Part::Programs];
            let end = vec![Part::Tray, Part::Status, Part::Clock, Part::Desktop];
            vec![Bar { parts: [Vec::new(), middle, end], ..Bar::default() }]
        },
        end: End::Usual,
    },
    Hand {
        // Ctrl with an arrow stays with the words of a text, as programs have it here.
        name: "macOS",
        note: to_say("A bar at the top, the programs at the bottom"),
        keys: &[
            ("launcher", "super+space"),
            ("layout next", "ctrl+space"),
            ("windows next", "super+tab"),
            ("windows previous", "super+shift+tab"),
            ("windows same next", "super+`"),
            ("close", "super+w"),
            ("hide", "super+m"),
            ("fullscreen", "super+ctrl+f"),
            ("ask overview", "ctrl+up"),
            ("show-desktop", "f11"),
            ("run plumora shot", "super+shift+4"),
            ("ask shot screen", "super+shift+3"),
            ("run plumora lock", "super+ctrl+q"),
            ("ask emoji", "super+ctrl+space"),
            ("ask leave", "super+shift+q"),
        ],
        bars: || {
            vec![
                top([vec![Part::Start], Vec::new(), vec![Part::Tray, Part::Status, Part::Clock]]),
                dock(Hides::Covered),
            ]
        },
        end: End::Left,
    },
    Hand {
        name: "GNOME",
        note: to_say("A thin bar at the top, and Super shows all windows"),
        keys: &[
            ("ask overview", "super"),
            ("launcher", "super+a"),
            (PANEL, "super+s"),
            ("hide", "super+h"),
            ("windows same next", "super+`"),
            ("workspace previous", "super+page-up"),
            ("workspace next", "super+page-down"),
            ("workspace take previous", "super+shift+page-up"),
            ("workspace take next", "super+shift+page-down"),
        ],
        bars: || {
            let parts = [vec![Part::Overview, Part::Start], vec![Part::Clock], vec![Part::Tray, Part::Status]];
            vec![top(parts), dock(Hides::Unused)]
        },
        end: End::Usual,
    },
    Hand {
        name: ARRANGING,
        note: to_say("A thin bar with the workspaces, and keys as in i3 and Sway"),
        keys: &[
            ("launcher", "super+d"),
            ("close", "super+shift+q"),
            ("fullscreen", "super+f"),
            ("float", "super+shift+space"),
            ("arrange next", "super+e"),
            ("widen", "super+r"),
            ("tabs", "super+w"),
            ("aside", "super+shift+minus"),
            ("aside show", "super+minus"),
            ("ask leave", "super+shift+e"),
        ],
        bars: || {
            let start = vec![Part::Workspaces, Part::Line, Part::Programs];
            vec![top([start, Vec::new(), vec![Part::Tray, Part::Status, Part::Clock]])]
        },
        end: End::Usual,
    },
];

/// It always stays, or it would lie over the titles of the windows.
fn top(parts: [Vec<Part>; 3]) -> Bar {
    Bar { edge: Edge::Top, hides: Hides::Never, size: 44, parts, ..Bar::default() }
}

fn dock(hides: Hides) -> Bar {
    Bar { hides, parts: [Vec::new(), vec![Part::Programs], Vec::new()], ..Bar::default() }
}

/// What a hand changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub keys: Lines,
    pub bars: Vec<Bar>,
    end: End,
}

/// The settings of which that is made.
static ALL: [&dyn Named; 3] = [&KEYS, &BARS, &BUTTONS];

impl Set {
    pub fn now(settings: &Settings) -> Self {
        Self { keys: settings.get(&KEYS), bars: settings.get(&BARS), end: settings.get(&BUTTONS) }
    }

    /// With the keys that somebody has given to programs and commands, unless the hand needs them.
    pub fn of(hand: &Hand, now: &Self) -> Self {
        let is_own = |does: &str| does.starts_with("run ") && !is_usual(does);
        let mut keys: Lines = now.keys.iter().filter(|(_, does)| is_own(does)).cloned().collect();
        for (does, wanted) in hand.keys {
            if let Some(one) = all().find(|one| one.does == *does) {
                give(&mut keys, one, wanted);
            }
        }
        Self { keys, bars: (hand.bars)(), end: hand.end }
    }

    /// Whether both do the same, in whatever order it was written.
    pub fn is_like(&self, other: &Self) -> bool {
        (&self.bars, self.end) == (&other.bars, other.end) && self.differs(other).is_empty()
    }

    /// Every action with other keys: what it is, its keys now, and those that it has in `other`.
    pub fn differs<'a>(&'a self, other: &'a Self) -> Vec<(&'a str, Option<&'a str>, Option<&'a str>)> {
        let own = |lines: &Lines, does: &str| lines.iter().any(|(_, known)| known == does);
        let usual = all().map(|one| (one.name, keys_of(&self.keys, one), keys_of(&other.keys, one)));
        let lost = self.keys.iter().filter(|(_, does)| !is_usual(does) && does != "none" && !own(&other.keys, does));
        let lost = lost.map(|(keys, does)| (does.as_str(), Some(keys.as_str()), None));
        usual.filter(|(_, now, then)| now != then).chain(lost).collect()
    }

    /// Whether the buttons of the titles go to the other side.
    pub fn moves_buttons(&self, other: &Self) -> bool {
        self.end != other.end
    }

    /// The names of the settings, and what they are then.
    pub fn written(&self) -> [(&'static str, String); 3] {
        [
            (KEYS.name, KEYS.kind.write(&self.keys).to_string()),
            (BARS.name, BARS.kind.write(&self.bars).to_string()),
            (BUTTONS.name, word(BUTTONS.kind.write(&self.end).as_str())),
        ]
    }
}

fn word(is: Option<&str>) -> String {
    is.unwrap_or_default().to_string()
}

fn all() -> impl Iterator<Item = &'static Usual> {
    WINDOWS.iter().chain(PLACES).chain(SYSTEM)
}

/// Where that stands which was before the last hand, for the way back.
fn place() -> PathBuf {
    let folder = env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    folder.unwrap_or_else(|| home().join(".local/state")).join("plumora/hands")
}

/// Keeps how it is now, in the words of the file with the settings.
pub fn remember(now: &Set) -> io::Result<()> {
    let line = |(name, is): (&str, String)| format!("{name} = {is}\n");
    plumora_base::write_whole(&place(), now.written().map(line).concat().as_bytes())
}

/// How it was before the last hand, if there was one.
pub fn before() -> Option<Vec<(&'static str, String)>> {
    read(&fs::read_to_string(place()).ok()?)
}

pub fn forget() {
    // One that stays only offers the way back once more.
    let _ = fs::remove_file(place());
}

fn read(text: &str) -> Option<Vec<(&'static str, String)>> {
    let is = |name: &str| text.lines().find_map(|line| Some(line.strip_prefix(name)?.strip_prefix(" = ")?.to_string()));
    ALL.iter().map(|setting| Some((setting.name(), is(setting.name())?))).collect()
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Settings;
    use plumora_look::words::{Language, Words};

    use super::{HANDS, Set, read};
    use crate::keys::{can_be, taken};

    fn set(settings: &[(&str, &str)]) -> Set {
        let mut all = Settings::default();
        for (name, is) in settings {
            all.set_typed(name, is).unwrap();
        }
        Set::now(&all)
    }

    #[test]
    fn windows_keeps_its_name() {
        let words = Words::of(Language::from_locale("th_TH.UTF-8"));
        let names = HANDS.map(|hand| hand.title(&words));
        assert_eq!(names[..4], ["Plumora", "Windows", "macOS", "GNOME"]);
        assert_ne!(names[4], "For arranging windows");
    }

    #[test]
    fn every_hand_gives_all_of_its_keys_and_no_two_the_same() {
        let now = set(&[]);
        for hand in &HANDS {
            let then = Set::of(hand, &now);
            for (does, keys) in hand.keys {
                assert!(then.keys.contains(&(keys.to_string(), does.to_string())), "{}: {does}", hand.name);
                assert!(can_be(keys) || *keys == "super", "{keys}");
                assert_eq!(taken(&then.keys, keys, does), None, "{}: {keys}", hand.name);
            }
            // Nobody is without a way to a program, to other windows and out.
            for does in ["launcher", "windows next", "close", "ask leave", "terminal"] {
                let one = super::all().find(|one| one.does == does).unwrap();
                assert!(super::keys_of(&then.keys, one).is_some(), "{}: {does}", hand.name);
            }
        }
    }

    #[test]
    fn the_first_hand_is_how_it_was_in_the_beginning() {
        let now = set(&[]);
        assert!(Set::of(&HANDS[0], &now).is_like(&now));
        assert!(!Set::of(&HANDS[2], &now).is_like(&now));
        let mac = Set::of(&HANDS[2], &now);
        assert!(Set::of(&HANDS[0], &mac).is_like(&now), "and it takes the others back");
        assert!(now.differs(&mac).contains(&("Close the window", Some("alt+f4"), Some("super+w"))));
    }

    #[test]
    fn keys_for_programs_stay_unless_the_hand_needs_them() {
        let now = set(&[("keyboard.keys", r#"["super+b = run firefox", "super+r = run foot", "alt+f4 = none"]"#)]);
        let then = Set::of(&HANDS[1], &now);
        assert!(then.keys.contains(&("super+b".into(), "run firefox".into())));
        assert!(now.differs(&then).contains(&("run foot", Some("super+r"), None)));
        assert!(now.differs(&then).contains(&("Close the window", None, Some("alt+f4"))));
    }

    #[test]
    fn the_way_back_leads_to_what_was_written() {
        let now = set(&[("keyboard.keys", r#"["super+b = run firefox"]"#), ("windows.buttons", "left")]);
        let text = now.written().map(|(name, is)| format!("{name} = {is}\n")).concat();
        let back: Vec<_> = read(&text).unwrap();
        let back: Vec<(&str, &str)> = back.iter().map(|(name, is)| (*name, is.as_str())).collect();
        assert_eq!(set(&back), now);
        assert_eq!(read("bar.all = []"), None);
    }
}
