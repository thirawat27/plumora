//! What all parts of Plumora share.

mod always;
mod files;
mod programs;
mod secret;
mod shape;
mod text;

pub use always::always;
pub use files::write_whole;
pub use programs::{place_of, prefix};
pub use secret::forget;
pub use shape::Area;
pub use text::clean;
