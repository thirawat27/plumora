//! What can happen to the signs.

use plumora_link::{Line, SignAct};
use zbus::Message;

use crate::calls::Silence;
use crate::sign::{Place, Told};

pub enum Event {
    /// Somebody says that there is a sign, and who says it.
    Came(String, String),
    Heard(Message),
    /// The bus has ended.
    Ended,
    Read(Place, Box<Result<Told, Silence>>),
    /// The lines of the menu that was opened with this turn, unless its program is silent.
    Menu(u32, Option<Vec<Line>>),
    Does(u32, SignAct),
}
