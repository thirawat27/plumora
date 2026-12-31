//! Why the command could not do something.

use std::io;

/// What was wrong, and with which number the command ends.
pub enum Failure {
    /// It was asked for something that does not exist.
    Asked(String),
    Failed(String),
    /// Nobody reads any more, as in `plumora setting | head -1`.
    Unheard,
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::BrokenPipe { Self::Unheard } else { Self::Failed(error.to_string()) }
    }
}
