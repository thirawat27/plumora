//! The files of the desktop folder on the wallpaper.

mod acts;
mod carry;
mod chosen;
mod deeds;
mod files;
mod grid;
mod hands;
mod moves;
mod naming;
mod places;
mod state;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;
mod tile;
mod trash;
mod view;
mod watch;

pub use state::{Icons, Room};
