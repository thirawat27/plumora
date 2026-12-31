//! All settings of Plumora: each one is described once, in `table`, and everything else comes from there. What somebody
//! has chosen is kept in one file that people can read and change.

mod bars;
mod file;
mod kinds;
mod lines;
mod lock;
mod looks;
mod manager;
mod notices;
mod rest;
mod salvage;
mod sets;
mod setting;
mod table;

pub use bars::{Bar, Bars, Edge, Hides, Part};
pub use file::{Settings, Wrong};
pub use kinds::{Choice, Kind, Names, Number, Switch, Text};
pub use lines::{PANEL, TALK, own_lines, tell_manager};
pub use lock::*;
pub use looks::{pack, unpack};
pub use manager::*;
pub use notices::*;
pub use rest::*;
pub use sets::{PROGRAM_SETS, ProgramSet, Sets, keep};
pub use setting::{Named, Setting};
pub use table::*;
pub use toml_edit::Value;

#[cfg(test)]
mod tests;
