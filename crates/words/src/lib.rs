//! What the desktop says, in the language of the person. The code has the English texts, so it reads as the screen does,
//! and a text without a translation is still said. The other languages are the files in `assets/words`.
//!
//! `cargo plumora check` finds every text in `say("...")`, `fill("...", ...)` and `to_say("...")` that such a file
//! lacks. A text that stands anywhere else, as in a table, goes through `to_say`.

mod calendars;
mod dates;
mod language;
mod now;
mod po;
mod usual;
mod weeks;
mod words;

pub use calendars::{Beside, Calendar};
pub use dates::read_time;
pub use language::Language;
pub use now::{at, now, zone};
pub use usual::Hours;
pub use weeks::first_cell;
pub use words::{Words, to_say};

#[cfg(test)]
mod tests;
