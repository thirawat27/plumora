//! What Plumora looks like: its colors, its pictures and its layers on the screen, drawn with Alovira.

mod graphics;
mod parts;
mod pictures;
mod stage;
mod theme;

pub use parts::{button, panel};
pub use pictures::{Picture, show_picture};
pub use plumora_surface as surface;
pub use stage::{Program, run};
pub use theme::theme;
