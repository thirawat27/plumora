//! Whether another one runs in this session.

use std::fs::File;
use std::path::PathBuf;

use rustix::fs::{FlockOperation, flock};

/// Holds it until it is dropped. Nothing if another one runs. Without such a folder there can be several.
pub fn only() -> Option<Option<File>> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let place = folder.map(|folder| folder.join("plumora"));
    let file = place.and_then(|place| {
        std::fs::create_dir_all(&place).ok()?;
        File::create(place.join("tasks.lock")).ok()
    });
    match file {
        Some(file) => flock(&file, FlockOperation::NonBlockingLockExclusive).is_ok().then_some(Some(file)),
        None => Some(None),
    }
}
