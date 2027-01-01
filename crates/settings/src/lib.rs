//! All settings of Plumora: each one is described once, in `table`, and everything else comes from there. What somebody
//! has chosen is kept in one file that people can read and change.

mod alarms;
mod bars;
mod file;
mod fingers;
mod folders;
mod kinds;
mod lines;
mod lock;
mod looks;
mod manager;
mod moving;
mod notices;
mod places;
mod rest;
mod salvage;
mod sets;
mod setting;
mod shelf;
mod shots;
mod spaces;
mod spoken;
mod table;
mod things;
mod titles;
mod videos;

pub use alarms::*;
pub use bars::{Bar, Bars, Edge, Hides, Part};
pub use file::{Settings, Wrong};
pub use fingers::*;
pub use folders::*;
pub use kinds::{Choice, Kind, Names, Number, Switch, Text};
pub use lines::{
    DRAW, KEYPAD, OVERVIEW, PANEL, READ_ALOUD, RECORD, TALK, chosen_lines, layouts, own_lines, tell_manager,
};
pub use lock::*;
pub use looks::{pack, unpack};
pub use manager::*;
pub use moving::{Arrival, Change, Parcel, can_move_back, move_back, move_in, pack_all};
pub use notices::*;
pub use places::{NETWORK_PLACES, NetworkPlace, Places, keep_place};
pub use rest::*;
pub use sets::{PROGRAM_SETS, ProgramSet, Sets, Work, keep};
pub use setting::{Named, Setting};
pub use shelf::{SHELF_EDGE, ShelfEdge};
pub use shots::*;
pub use spaces::*;
pub use spoken::spoken;
pub use table::*;
pub use things::*;
pub use titles::*;
pub use toml_edit::Value;
pub use videos::*;

#[cfg(test)]
mod tests;
