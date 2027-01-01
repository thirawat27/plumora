//! The notices of the desktop itself, and who hears what becomes of them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use plumora_base::{complain, plain};
use plumora_link::{Button, Drawn, Notice, Sender, Weight};

use crate::board::{Why, Word};
use crate::read::{Came, Stays};

/// The name under which the desktop itself says something.
pub const OWN: &str = "plumora";
/// The owner of those with a tag. No program on a bus can have such a name.
const HERE: &str = "here";

/// One that stays until somebody has seen it, or is short.
#[derive(Clone, Debug, Default)]
pub struct Own {
    /// There is only one with the same tag.
    pub tag: String,
    pub title: String,
    pub text: String,
    /// A picture of the desktop itself, such as `timer`, or nothing.
    pub icon: String,
    /// It comes also when nobody wants to be disturbed.
    pub is_urgent: bool,
    /// One that is called [`Button::WHOLE`] is a click on the notice itself.
    /// It goes from the screen after the usual time. In the list it stays, with its buttons.
    pub is_short: bool,
    pub buttons: Vec<Button>,
    /// Something else is heard for it already.
    pub is_silent: bool,
}

/// More do not wait until there is a bus.
const WAITING: usize = 50;

type Hear = Box<dyn Fn(String, Option<String>) + Send>;

/// Those that wait until they can be shown, and who hears what becomes of them.
#[derive(Clone, Default)]
pub struct Owns {
    waiting: Arc<Mutex<Vec<Own>>>,
    hears: Arc<Mutex<Option<Hear>>>,
}

impl Owns {
    pub fn on_answer(&self, hear: Hear) {
        *self.hears.lock().unwrap_or_else(PoisonError::into_inner) = Some(hear);
    }

    fn waiting(&self) -> MutexGuard<'_, Vec<Own>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&self, own: Own) {
        let mut waiting = self.waiting();
        waiting.retain(|known| known.tag != own.tag);
        waiting.push(own);
        let over = waiting.len().saturating_sub(WAITING);
        waiting.drain(..over);
    }

    pub fn forget(&self, tag: &str) {
        self.waiting().retain(|known| known.tag != tag);
    }

    pub fn take(&self) -> Vec<Own> {
        std::mem::take(&mut *self.waiting())
    }
}

/// Those with a tag that are there now, by their numbers.
#[derive(Default)]
pub struct Tags(HashMap<u32, String>);

impl Tags {
    /// The number of the one with this tag, or 0.
    pub fn number(&self, tag: &str) -> u32 {
        self.0.iter().find(|(_, known)| *known == tag).map_or(0, |(number, _)| *number)
    }

    pub fn add(&mut self, number: u32, tag: String) {
        self.0.insert(number, tag);
    }

    /// Whether it was about one of these. Then nobody on the bus has to hear it.
    pub fn hear(&mut self, owner: &str, word: &Word, owns: &Owns) -> bool {
        if owner != HERE {
            return false;
        }
        let (number, button) = match word {
            Word::Chosen(number, button) => (number, Some(button.clone())),
            Word::Closed(number, Why::Person) => (number, None),
            Word::Closed(number, _) => {
                self.0.remove(number);
                return true;
            }
            Word::Token(..) | Word::Replied(..) => return true,
        };
        if let Some(tag) = self.0.remove(number) {
            match &*owns.hears.lock().unwrap_or_else(PoisonError::into_inner) {
                Some(hear) => hear(tag, button),
                None => complain!("plumora-daemon: nobody hears what was done with a notice of the desktop"),
            }
        }
        true
    }
}

pub fn came(own: &Own) -> Came {
    let shown = shown(&own.title, &own.text, own.is_urgent, &own.icon);
    let (whole, buttons): (Vec<_>, Vec<_>) =
        own.buttons.iter().cloned().partition(|button| button.name == Button::WHOLE);
    let notice = Notice { buttons, opens: !whole.is_empty(), is_silent: own.is_silent, ..shown };
    let owner = Some(HERE.into());
    let stays = if own.is_short { Stays::Usual } else { Stays::UntilClosed };
    Came { notice, owner, stays, is_transient: false, is_resident: false }
}

/// One without a tag. Nobody waits for what becomes of it.
pub fn plain_one(title: &str, text: &str, is_urgent: bool, icon: &str, file: Option<PathBuf>) -> Came {
    let stays = if is_urgent { Stays::UntilClosed } else { Stays::Usual };
    let file = file.filter(|file| file.is_absolute());
    let drawn = |file: &str| Drawn { name: file.into(), ..Drawn::default() };
    let picture = file.as_ref().and_then(|file| file.to_str()).map(drawn);
    // Somebody has just done what gives a file, and knows.
    let notice = Notice { picture, is_silent: file.is_some(), file, ..shown(title, text, is_urgent, icon) };
    Came { notice, owner: None, stays, is_transient: false, is_resident: false }
}

fn shown(title: &str, text: &str, is_urgent: bool, icon: &str) -> Notice {
    let from = Sender { program: OWN.into(), name: "Plumora".into() };
    let weight = if is_urgent { Weight::Urgent } else { Weight::default() };
    let (title, text) = (plain(title, 1, 200), plain(text, 12, 600));
    Notice { from, title, text, weight, icon: Drawn { name: icon.into(), ..Drawn::default() }, ..Notice::default() }
}
