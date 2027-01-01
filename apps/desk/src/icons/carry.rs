//! Icons that somebody pulls away: to another place of the desktop, or into another program.

use std::ffi::OsString;
use std::sync::mpsc::Receiver;

use alovira::Vec2;
use plumora_deeds::Report;

use super::grid::Cell;

#[derive(Clone, Debug)]
pub struct Carry {
    pub names: Vec<OsString>,
    /// Where they were taken.
    pub from: Vec2,
    /// Where they are, as long as that is on the desktop.
    pub over: Option<Vec2>,
    /// Somebody has let go, and perhaps still says where.
    pub has_ended: bool,
}

/// Copies on their way, and the cell where the first of them is to stand.
pub struct Coming {
    pub comes: Receiver<Report>,
    pub cell: Option<Cell>,
}
