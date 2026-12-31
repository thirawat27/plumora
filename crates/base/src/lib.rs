//! What all parts of Plumora share.

mod always;
mod files;
mod programs;
mod shape;
mod text;

pub use always::always;
pub use files::write_whole;
pub use programs::place_of;
pub use shape::Area;
pub use text::clean;
