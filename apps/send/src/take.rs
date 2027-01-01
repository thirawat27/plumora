//! Files that come from a phone. Each is only seen under its name once it is whole, and replaces none.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use plumora_files::{numbered, put};

/// So much stays free, so that the computer goes on.
const FREE: u64 = 512 << 20;

pub fn has_room(folder: &Path, long: u64) -> bool {
    let free = rustix::fs::statvfs(folder).map(|disk| disk.f_bavail.saturating_mul(disk.f_frsize));
    free.is_ok_and(|free| long.checked_add(FREE).is_some_and(|needed| needed <= free))
}

/// A file that is not whole yet. It goes with this, unless it was kept.
pub struct Part {
    path: PathBuf,
    file: File,
    is_kept: bool,
}

impl Part {
    /// `word` is one that nobody can guess, so that no link waits there.
    pub fn new(folder: &Path, word: &str) -> io::Result<Self> {
        let path = folder.join(format!(".{word}.part"));
        Ok(Self { file: File::create_new(&path)?, path, is_kept: false })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file(&mut self) -> &mut File {
        &mut self.file
    }

    /// Gives it this name, or the next one that is free, and says which one it was.
    pub fn keep(&mut self, name: &OsStr) -> io::Result<OsString> {
        self.file.sync_all()?;
        for number in 1..1000 {
            let name = numbered(name, number);
            match put(&self.path, &self.path.with_file_name(&name)) {
                Ok(()) => {
                    self.is_kept = true;
                    return Ok(name);
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if !self.is_kept {
            // It may have gone with the window already.
            let _ = fs::remove_file(&self.path);
        }
    }
}
