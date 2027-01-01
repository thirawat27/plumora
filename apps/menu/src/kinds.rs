//! The parts of the menu at its side.

use alovira::{Icon, icons};
use plumora_look::programs::Program;
use plumora_look::words::to_say;

use crate::sets::WORK;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Part {
    #[default]
    Favorites,
    All,
    /// By its number in [`KINDS`].
    Kind(usize),
    /// Of programs, and of work.
    Sets,
    Places,
    Recent,
}

pub struct Kind {
    title: &'static str,
    icon: Icon,
    /// How .desktop files call it.
    categories: &'static [&'static str],
}

/// A program belongs to the first one that has it, and one that says nothing to the last.
pub const KINDS: [Kind; 10] = [
    Kind { title: to_say("Games"), icon: icons::GAMEPAD, categories: &["Game"] },
    Kind { title: to_say("Programming"), icon: icons::CODE, categories: &["Development"] },
    Kind { title: to_say("Office"), icon: icons::DOCUMENT, categories: &["Office", "TextEditor"] },
    Kind { title: to_say("Design"), icon: icons::PALETTE, categories: &["Graphics"] },
    Kind { title: to_say("Media"), icon: icons::PHOTO, categories: &["AudioVideo", "Audio", "Video"] },
    Kind { title: to_say("Internet"), icon: icons::GLOBE, categories: &["Network"] },
    Kind { title: to_say("Learning"), icon: icons::BOOK_OPEN, categories: &["Education", "Science"] },
    Kind { title: to_say("System"), icon: icons::GEAR, categories: &["System", "Settings"] },
    Kind { title: to_say("Tools"), icon: icons::TOOLBOX, categories: &["Utility"] },
    Kind { title: to_say("Others"), icon: icons::APPS, categories: &[] },
];

pub fn kind_of(program: &Program) -> usize {
    let has = |kind: &Kind| program.categories.iter().any(|it| kind.categories.contains(&it.as_str()));
    KINDS.iter().position(has).unwrap_or(KINDS.len() - 1)
}

/// Those that have something in them.
pub fn parts(programs: &[Program]) -> Vec<Part> {
    let used: Vec<usize> = programs.iter().filter(|program| program.is_shown).map(kind_of).collect();
    let kinds = (0..KINDS.len()).filter(|number| used.contains(number)).map(Part::Kind);
    let first = [Part::Favorites, Part::All].into_iter();
    first.chain(kinds).chain([Part::Sets, Part::Places, Part::Recent]).collect()
}

impl Part {
    /// Programs that somebody uses most, those of each kind, and everything else.
    pub fn group(self) -> usize {
        match self {
            Self::Favorites | Self::All => 0,
            Self::Kind(_) => 1,
            Self::Sets | Self::Places | Self::Recent => 2,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Favorites => to_say("Favorites"),
            Self::All => to_say("All apps"),
            Self::Kind(number) => KINDS[number].title,
            Self::Sets => WORK,
            Self::Places => to_say("Places"),
            Self::Recent => to_say("Recent files"),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Favorites => icons::STAR,
            Self::All => icons::APPS,
            Self::Kind(number) => KINDS[number].icon,
            Self::Sets => icons::WINDOW,
            Self::Places => icons::FOLDER,
            Self::Recent => icons::HISTORY,
        }
    }
}
