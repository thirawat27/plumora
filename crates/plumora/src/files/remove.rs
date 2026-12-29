//! Removes for ever, and never more than was meant: no link is followed, and what is on another disk stays.

use super::{Failure, Job, is_hidden_name};
use rustix::fd::{AsRawFd, OwnedFd};
use rustix::fs::{self as sys, AtFlags, CWD, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::ffi::OsString;
use std::fs::File;
use std::io::{ErrorKind, Result};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// So long a copy that was cut off stays. Another computer can write to the same disk, and not every one
/// tells the others about its locks.
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// So many folders are open at once. A program may not have many, and a path can be deeper than that.
const OPEN: usize = 64;

/// A folder of which the rest still has to go.
struct Level {
    /// Without it the way back leads there from the one below.
    folder: Option<OwnedFd>,
    /// The numbers of the folder and of its disk.
    id: (u64, u64),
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
    let mut levels = vec![Level::new(folder, above.to_path_buf(), vec![name.to_owned()])?];
    while let Some(level) = levels.last_mut() {
        let Some(name) = level.inside.pop() else {
            let done = levels.pop().filter(|_| !levels.is_empty());
            let (Some(done), Some(level)) = (done, levels.last_mut()) else { break };
            level.is_kept |= done.is_kept;
            let above = level.back_from(&done)?;
            if !done.is_kept {
                let name = done.path.file_name().unwrap_or_default();
                is_gone(sys::unlinkat(above, name, AtFlags::REMOVEDIR))?;
            }
            continue;
        };
        let above = level.folder.as_ref().ok_or(ErrorKind::ResourceBusy)?;
        let data = match sys::statat(above, &name, AtFlags::SYMLINK_NOFOLLOW) {
            Err(Errno::NOENT) => continue,
            data => data?,
        };
        if FileType::from_raw_mode(data.st_mode) != FileType::Directory {
            is_gone(sys::unlinkat(above, &name, AtFlags::empty()))?;
            continue;
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let folder = sys::openat(above, &name, flags, Mode::empty())?;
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
        levels.push(Level::new(folder, path, inside)?);
        if let Some(far) = levels.len().checked_sub(OPEN + 1) {
            levels[far].folder = None;
        }
    }
    Ok(())
}

impl Level {
    fn new(folder: OwnedFd, path: PathBuf, inside: Vec<OsString>) -> Result<Self> {
        Ok(Self { id: id_of(&folder)?, folder: Some(folder), path, inside, is_kept: false })
    }

    /// Opens it again from one that was in it. That one can stand somewhere else by now, where nothing may go.
    fn back_from(&mut self, below: &Self) -> Result<&OwnedFd> {
        if self.folder.is_none() {
            let below = below.folder.as_ref().ok_or(ErrorKind::ResourceBusy)?;
            let folder =
                sys::openat(below, "..", OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?;
            if id_of(&folder)? != self.id {
                return Err(ErrorKind::ResourceBusy.into());
            }
            self.folder = Some(folder);
        }
        self.folder.as_ref().ok_or_else(|| ErrorKind::ResourceBusy.into())
    }
}

fn id_of(folder: &OwnedFd) -> Result<(u64, u64)> {
    let data = sys::fstat(folder)?;
    Ok((data.st_dev, data.st_ino))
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

/// Removes what copies into the folder of a job have left that were cut off, such as by a power cut. None of
/// them is the only one: what is moved goes from its old place only after the new one has its name.
pub fn clear_left_overs(job: &Job, now: SystemTime) {
    let is_from_one = |source: &PathBuf| {
        let real = source.canonicalize().unwrap_or_default();
        source.iter().chain(&real).any(is_hidden_name)
    };
    // Somebody has found one, and wants to keep what is in it.
    if job.sources.iter().any(is_from_one) {
        return;
    }
    let Ok(entries) = job.folder.read_dir() else { return };
    for entry in entries.flatten().filter(|entry| is_hidden_name(&entry.file_name())) {
        let path = entry.path();
        // It is held until it is gone.
        let Some(_lock) = left_over(&path, now) else { continue };
        let mut failures = Vec::new();
        if let Err(error) = remove_all(&path, true, &mut failures) {
            eprintln!("{}: {error}", path.display());
        }
    }
}

/// Opens one, if it is old, belongs to this person and nobody writes it.
fn left_over(path: &Path, now: SystemTime) -> Option<File> {
    let is_plain = |data: &std::fs::Metadata| data.is_file() || data.is_dir();
    path.symlink_metadata().ok().filter(is_plain)?;
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = File::from(sys::openat(CWD, path, flags, Mode::empty()).ok()?);
    let data = file.metadata().ok().filter(is_plain)?;
    // The copy has the time of the old one, and only the other time tells when it was written.
    let written = UNIX_EPOCH + Duration::from_secs(data.ctime().max(data.mtime()).try_into().ok()?);
    let is_old = now.duration_since(written).is_ok_and(|age| age > DAY);
    let is_own = data.uid() == rustix::process::getuid().as_raw();
    (is_old && is_own && file.try_lock().is_ok()).then_some(file)
}
