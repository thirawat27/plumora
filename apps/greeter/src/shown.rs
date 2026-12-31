//! What is on every screen, and what somebody wants there.

use std::path::Path;

use plumora_look::Menu;
use plumora_look::programs::Session;
use plumora_look::surface::ScreenId;

use crate::asked::Asked;
use crate::people::Person;
use crate::power::Way;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    /// One of the list.
    Person(usize),
    /// Somebody else, by the name that was typed. It is empty until then.
    Other(String),
}

/// What somebody wants with a key or a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Answer,
    Person(usize),
    Other,
    Session(usize),
    Way(Way),
    /// The menu has opened or closed, or something was typed.
    Changes,
}

/// What is on every screen.
pub struct Shown {
    pub people: Vec<Person>,
    pub who: Who,
    /// The first one of the row, if not all have room.
    pub first: usize,
    pub sessions: Vec<Session>,
    pub session: usize,
    pub ways: Vec<Way>,
    pub asked: Asked,
    /// Whether somebody sees what they type.
    pub sees: bool,
    /// Why the computer is still on.
    pub not_left: Option<Way>,
    pub menu: Option<(ScreenId, Menu<Does>)>,
    /// Another one each time when somebody else is asked: the keys go to the field then.
    pub turn: u32,
}

impl Shown {
    /// The picture of whoever is asked.
    pub fn picture(&self) -> Option<&Path> {
        match self.who {
            Who::Person(number) => self.people.get(number)?.picture.as_deref(),
            Who::Other(_) => None,
        }
    }
}
