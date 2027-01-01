//! Icons that somebody pulls away: to another place of the desktop, or into another program.

use std::ffi::OsString;

use alovira::Vec2;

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
