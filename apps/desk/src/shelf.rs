//! The shelf: a panel at the edge of a screen for files, pictures and texts on their way from one place to another.
//!
//! A program does not learn that somebody pulls something elsewhere. So a strip lies at the edge that nobody sees, and the
//! panel comes when something is pulled over it.

mod hands;
mod sheet;
mod state;
mod store;
#[cfg(test)]
mod tests;
mod view;

pub use state::Shelf;
