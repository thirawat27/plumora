//! Removes for ever, and never more than was meant: no link is followed, and what is on another disk stays.

use super::Failure;
use rustix::fd::{AsRawFd, OwnedFd};
use rustix::fs::{self as sys, AtFlags, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::ffi::OsString;
use std::io::{ErrorKind, Result};
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// A folder of which the rest still has to go.
struct Level {
    folder: OwnedFd,
    path: PathBuf,
    inside: Vec<OsString>,
    /// Whether there is something in it that stays.
    is_kept: bool,
}

/// Removes something with everything in it. What stays there is told.
pub fn remove(path: &Path) -> Vec<Failure> {
    let mut failures = Vec::new();
    if let Err(error) = remove_all(path, false, &mut failures)
        && error.kind() != ErrorKind::NotFound
    {
        failures.push(Failure { path: path.to_path_buf(), error });
    }
    failures
}

/// A copy of our own can have folders in which nobody may write.
fn remove_all(path: &Path, is_copy: bool, failures: &mut Vec<Failure>) -> Result<()> {
    let (Some(above), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(ErrorKind::InvalidInput.into());
    };
    let folder = sys::open(above, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?;
    let place = place_of(&folder)?;
    let mut levels =
        vec![Level { folder, path: above.to_path_buf(), inside: vec![name.to_owned()], is_kept: false }];
    while let Some(level) = levels.last_mut() {
        let Some(name) = level.inside.pop() else {
            let done = levels.pop().filter(|_| !levels.is_empty());
            let (Some(done), Some(level)) = (done, levels.last_mut()) else { break };
            level.is_kept |= done.is_kept;
            if !done.is_kept {
                let name = done.path.file_name().unwrap_or_default();
                is_gone(sys::unlinkat(&level.folder, name, AtFlags::REMOVEDIR))?;
            }
            continue;
        };
        let data = match sys::statat(&level.folder, &name, AtFlags::SYMLINK_NOFOLLOW) {
            Err(Errno::NOENT) => continue,
            data => data?,
        };
        if FileType::from_raw_mode(data.st_mode) != FileType::Directory {
            is_gone(sys::unlinkat(&level.folder, &name, AtFlags::empty()))?;
            continue;
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let folder = sys::openat(&level.folder, &name, flags, Mode::empty())?;
        let path = level.path.join(&name);
        // Asked of what is open: that stays the same, whatever is mounted there now.
        if place_of(&folder)? != place {
            level.is_kept = true;
            failures.push(Failure { path, error: ErrorKind::CrossesDevices.into() });
            continue;
        }
        if is_copy {
            sys::fchmod(&folder, Mode::RWXU)?;
        }
        let inside = names_of(&folder)?;
        levels.push(Level { folder, path, inside, is_kept: false });
    }
    Ok(())
}

fn is_gone(result: rustix::io::Result<()>) -> Result<()> {
    match result {
        Err(Errno::NOENT) => Ok(()),
        result => Ok(result?),
    }
}

/// The number of the disk, and that of the place where it is mounted: the same disk can be there twice.
fn place_of(folder: &OwnedFd) -> Result<(u64, u64)> {
    let text = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", folder.as_raw_fd()))?;
    let number = text.lines().find_map(|line| line.strip_prefix("mnt_id:")?.trim().parse().ok());
    Ok((sys::fstat(folder)?.st_dev, number.ok_or(ErrorKind::Unsupported)?))
}

fn names_of(folder: &OwnedFd) -> Result<Vec<OsString>> {
    let names = Dir::read_from(folder)?.map(|entry| Ok(entry?.file_name().to_bytes().to_vec()));
    let names = names.filter(|name| !matches!(name.as_deref(), Ok(b"." | b"..")));
    names.map(|name| name.map(OsString::from_vec)).collect()
}
