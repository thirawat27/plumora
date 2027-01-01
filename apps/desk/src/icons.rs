//! The files of the desktop folder on the wallpaper.

pub mod acts;
mod bring;
mod carry;
pub mod deeds;
mod files;
pub mod grid;
mod hands;
mod naming;
mod places;
mod shortcuts;
mod state;
#[cfg(test)]
mod tests;
mod tile;
mod view;
mod watch;

pub use hands::REACH;
pub use state::{Icons, Room};
