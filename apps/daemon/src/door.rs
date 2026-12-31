//! The socket.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

/// Takes the place of a daemon that has crashed, but not that of one that still runs.
pub fn open(place: &Path) -> io::Result<UnixListener> {
    if let Some(folder) = place.parent() {
        DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    }
    match UnixListener::bind(place) {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            if UnixStream::connect(place).is_ok() {
                return Err(io::Error::new(error.kind(), "another daemon runs already"));
            }
            fs::remove_file(place)?;
            UnixListener::bind(place)
        }
        other => other,
    }
}
