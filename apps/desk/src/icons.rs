//! The files of the desktop folder on the wallpaper.

mod acts;
mod bring;
mod carry;
mod deeds;
mod files;
mod grid;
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
