//! What can happen to the notices.

use plumora_bus::Later;
use plumora_link::NoticeAct;
use zbus::Message;

use crate::read::Came;

pub enum Event {
    /// A program sends one, wants the place of that with this number, and waits for the number that it gets.
    Came(Box<Came>, u32, Later<u32>),
    /// A program takes its own back.
    Back(u32),
    Heard(Message),
    /// The bus has ended.
    Ended,
    Does(NoticeAct),
    /// The desktop itself has something to show.
    Ring,
    /// The desktop takes the one with this tag back.
    TakeBack(String),
    /// Somebody has chosen something else in the settings.
    Ways,
    /// Others begin to see the screen, or do not see it any more.
    Shown(bool),
}
