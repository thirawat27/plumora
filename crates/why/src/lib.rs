//! Finds out why the computer is slow, has no internet, makes no sound, or why its battery empties fast. Nothing here
//! changes anything: it only says what is wrong, and what would mend it.

mod battery;
mod end;
mod finding;
mod ground;
mod network;
mod slow;
mod sound;

pub use battery::battery;
pub use end::ask_to_end;
pub use finding::{About, Finding, Mend};
pub use ground::{Ground, sound_answers};
pub use network::network;
pub use slow::{Slow, slow};
pub use sound::sound;
