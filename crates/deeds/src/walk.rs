//! Looks how much there is, and whether one folder lies in another.

use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

use rustix::fs::{Mode, OFlags, Stat, openat};

use crate::partner::Control;
use crate::place::{Folder, is_same};

/// How much is in some files and folders, without what links name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub bytes: u64,
    /// What they need on a disk, which is less if parts of them are empty.
    pub room: u64,
    /// Everything that is no folder.
    pub files: u64,
    pub folders: u64,
}

/// What cannot be read is left out. Ends early when somebody stops it.
pub fn sum(all: &[PathBuf], control: &Control) -> Sum {
    let mut sum = Sum::default();
    let mut waiting = all.to_vec();
    while let Some(path) = waiting.pop() {
        let Ok(is) = fs::symlink_metadata(&path) else { continue };
        if control.is_stopped() {
            break;
        }
        if is.is_dir() {
            sum.folders += 1;
            waiting.extend(fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path()));
        } else {
            sum.files += 1;
            if is.is_file() {
                sum.bytes += is.size();
                sum.room += is.size().min(is.blocks() * 512);
            }
        }
    }
    sum
}

/// Whether this folder is that one, or somewhere in it. Links do not hide it.
pub(crate) fn is_within(folder: &Folder, other: &Stat) -> io::Result<bool> {
    let mut here = folder.own()?;
    let mut fd = folder.fd.try_clone()?;
    loop {
        if is_same(&here, other) {
            return Ok(true);
        }
        fd = openat(&fd, "..", OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?;
        let above = rustix::fs::fstat(&fd)?;
        // Nothing is above the first one.
        if is_same(&above, &here) {
            return Ok(false);
        }
        here = above;
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::{Sum, is_within, sum};
    use crate::partner::Control;
    use crate::place::Folder;

    #[test]
    fn links_are_counted_and_not_followed() {
        let top = std::env::temp_dir().join(format!("plumora-walk-{}", std::process::id()));
        fs::create_dir_all(top.join("a/b")).unwrap();
        fs::write(top.join("a/b/c"), [0; 100]).unwrap();
        symlink("/", top.join("a/root")).unwrap();
        symlink(top.join("a/b"), top.join("link")).unwrap();
        let is = sum(&[top.join("a")], &Control::default());
        assert_eq!(is, Sum { bytes: 100, room: 100, files: 2, folders: 2 });
        let folder = |name: &str| Folder::open(&top.join(name)).unwrap();
        let is_in = |one: &str, other: &str| is_within(&folder(one), &folder(other).own().unwrap()).unwrap();
        assert!(is_in("a/b", "a") && is_in("link", "a") && is_in("a", "a"));
        assert!(!is_in("a", "a/b"));
        fs::remove_dir_all(top).unwrap();
    }
}
