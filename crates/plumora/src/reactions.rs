//! What a corner of the screen, some fingers on the touchpad or the edge of a touchscreen can do.

use crate::words::Word;

/// One of `USUAL`, or a program by its identifier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reaction {
    Usual(usize),
    Start(String),
}

/// What there is to choose beside the programs.
pub struct Usual {
    /// For files and programs.
    pub name: &'static str,
    pub word: Word,
    /// The name of its drawing.
    pub drawing: &'static str,
    /// What labwc does, in its words. `{}` is whether it goes round.
    action: &'static str,
}

const fn usual(name: &'static str, word: Word, drawing: &'static str, action: &'static str) -> Usual {
    Usual { name, word, drawing, action }
}

pub static USUAL: [Usual; 10] = [
    usual("nothing", Word::Nothing, "", ""),
    usual(
        "overview",
        Word::AllWindows,
        "overview",
        "<action name=\"Execute\" command=\"plumora overview\"/>",
    ),
    usual("menu", Word::StartMenu, "program", "<action name=\"Execute\" command=\"plumora menu\"/>"),
    usual("panel", Word::QuickPanel, "settings", "<action name=\"Execute\" command=\"plumora panel\"/>"),
    usual("desktop", Word::ShowDesktop, "wallpaper", "<action name=\"ToggleShowDesktop\"/>"),
    usual("lock", Word::Lock, "lock", "<action name=\"Execute\" command=\"plumora-lock\"/>"),
    usual("next", Word::NextSpace, "workspaces", "<action name=\"GoToDesktop\" to=\"right\" wrap=\"{}\"/>"),
    usual(
        "previous",
        Word::PreviousSpace,
        "workspaces",
        "<action name=\"GoToDesktop\" to=\"left\" wrap=\"{}\"/>",
    ),
    usual("fill", Word::FillScreen, "title-bar", "<action name=\"ToggleMaximize\"/>"),
    usual("hide", Word::PutAway, "bar", "<action name=\"Iconify\"/>"),
];

/// Before the identifier of a program.
const START: &str = "start:";

impl Default for Reaction {
    fn default() -> Self {
        Self::Usual(0)
    }
}

impl Reaction {
    /// One of `USUAL` by its name. Only for names that are there.
    pub fn of(name: &str) -> Self {
        Self::Usual(USUAL.iter().position(|usual| usual.name == name).unwrap_or(0))
    }

    /// What does not exist does nothing.
    fn read(text: &str) -> Self {
        match text.strip_prefix(START) {
            Some(id) if !id.is_empty() && is_program(id) => Self::Start(id.to_string()),
            _ => Self::of(text),
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Usual(index) => USUAL[*index].name.to_string(),
            Self::Start(id) => format!("{START}{id}"),
        }
    }

    /// For the file of labwc.
    pub fn action(&self, round: bool) -> String {
        match self {
            Self::Usual(index) => USUAL[*index].action.replace("{}", if round { "yes" } else { "no" }),
            Self::Start(id) => format!("<action name=\"Execute\" command=\"plumora start {id}\"/>"),
        }
    }
}

/// Some of them in one line, with nothing in the places that it does not name.
pub fn read<const N: usize>(text: &str) -> [Reaction; N] {
    let mut parts = text.split(',').map(str::trim);
    std::array::from_fn(|_| parts.next().map(Reaction::read).unwrap_or_default())
}

/// The same line, without the places at the end that do nothing.
pub fn write(all: &[Reaction]) -> String {
    let last = all.iter().rposition(|reaction| *reaction != Reaction::default()).unwrap_or(0);
    all.iter().take(last + 1).map(Reaction::text).collect::<Vec<_>>().join(",")
}

/// Whether the name of a program can stand in the files of others.
pub fn is_program(name: &str) -> bool {
    name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.+".contains(c))
}

/// The corners of the screen, in the words of labwc and for people.
pub const CORNERS: [(&str, &str); 4] = [
    ("top-left", "\u{2196}"),
    ("top-right", "\u{2197}"),
    ("bottom-left", "\u{2199}"),
    ("bottom-right", "\u{2198}"),
];

/// What some fingers can do, in the words of labwc and for people.
pub const WAYS: [(&str, Word); 7] = [
    ("left", Word::SwipeLeft),
    ("right", Word::SwipeRight),
    ("up", Word::SwipeUp),
    ("down", Word::SwipeDown),
    ("in", Word::PinchIn),
    ("out", Word::PinchOut),
    ("hold", Word::HoldStill),
];
pub const FINGERS: [usize; 3] = [3, 4, 5];
/// All of `WAYS` with three fingers, then with four and with five.
pub const GESTURES: usize = WAYS.len() * FINGERS.len();

pub const EDGES: [(&str, Word); 4] =
    [("left", Word::AtLeft), ("right", Word::AtRight), ("top", Word::Above), ("bottom", Word::Below)];

/// Fingers that move a page to the left bring what is to its right.
pub fn usual_gestures() -> [Reaction; GESTURES] {
    read("next,previous,overview")
}

pub fn usual_corners() -> [Reaction; 4] {
    read("overview")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reaction_is_kept_and_nothing_else() {
        let all: [Reaction; 4] = read("overview, start:org.mozilla.firefox,odd,start:a\"/><b");
        assert_eq!(all[0], Reaction::of("overview"));
        assert_eq!(all[1], Reaction::Start("org.mozilla.firefox".to_string()));
        // What comes from a file goes into one that starts programs.
        assert_eq!(all[2..], [Reaction::default(), Reaction::default()]);
        assert_eq!(write(&all), "overview,start:org.mozilla.firefox");
        assert_eq!(write(&read::<3>("")), "nothing");
        assert_eq!(write(&read::<3>("nothing,menu,nothing")), "nothing,menu");
        assert_eq!(read::<4>(&write(&all)), all);
        assert_eq!((read(""), read("start:")), <([Reaction; 2], [Reaction; 1])>::default());
    }

    #[test]
    fn labwc_hears_what_to_do() {
        assert_eq!(
            Reaction::of("next").action(false),
            "<action name=\"GoToDesktop\" to=\"right\" wrap=\"no\"/>"
        );
        assert_eq!(
            Reaction::Start("foot".to_string()).action(true),
            "<action name=\"Execute\" command=\"plumora start foot\"/>"
        );
        assert_eq!(Reaction::default().action(true), "");
        for (index, usual) in USUAL.iter().enumerate() {
            assert_eq!(Reaction::of(usual.name), Reaction::Usual(index));
            assert_eq!(usual.action.is_empty(), index == 0);
        }
    }
}
