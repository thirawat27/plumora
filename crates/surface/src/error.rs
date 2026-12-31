//! What can go wrong with the window manager.

use std::fmt;
use std::io;

use wayland_client::backend::WaylandError;
use wayland_client::globals::GlobalError;
use wayland_client::{ConnectError, DispatchError};

#[derive(Debug)]
pub enum Error {
    /// There is no window manager to talk to.
    Absent(String),
    /// It does not know something that is needed.
    Unable(String),
    /// It has ended, or it ended the connection.
    Lost(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent(why) => write!(f, "no window manager: {why}"),
            Self::Unable(what) => write!(f, "the window manager is unable: {what}"),
            Self::Lost(why) => write!(f, "the window manager has gone: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ConnectError> for Error {
    fn from(error: ConnectError) -> Self {
        Self::Absent(error.to_string())
    }
}

impl From<GlobalError> for Error {
    fn from(error: GlobalError) -> Self {
        Self::Absent(error.to_string())
    }
}

impl From<DispatchError> for Error {
    fn from(error: DispatchError) -> Self {
        Self::Lost(error.to_string())
    }
}

impl From<WaylandError> for Error {
    fn from(error: WaylandError) -> Self {
        Self::Lost(error.to_string())
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Lost(error.to_string())
    }
}
