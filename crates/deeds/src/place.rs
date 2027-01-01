//! Folders that are held open, so that nobody can put a link in their place meanwhile, and what is in them.

use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, Stat, fstat, fsync, openat, statat};
use rustix::io::Errno;

use crate::partner::There;

pub(crate) struct Folder {
    pub(crate) fd: OwnedFd,
    pub(crate) path: PathBuf,
}

impl Folder {
    /// Whatever the path names, also through links: somebody has chosen it.
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let path = if path.as_os_str().is_empty() { Path::new(".") } else { path };
        let fd = openat(CWD, path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?;
        Ok(Self { fd, path: path.to_path_buf() })
    }

    /// A folder in it, and never what a link names.
    pub(crate) fn enter(&self, name: &OsStr) -> io::Result<Self> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        Ok(Self { fd: openat(&self.fd, name, flags, Mode::empty())?, path: self.path.join(name) })
    }

    /// What has this name, without following it.
    pub(crate) fn stat(&self, name: &OsStr) -> io::Result<Stat> {
        Ok(statat(&self.fd, name, AtFlags::SYMLINK_NOFOLLOW)?)
    }

    /// The same, or nothing if nothing has it.
    pub(crate) fn find(&self, name: &OsStr) -> io::Result<Option<Stat>> {
        match self.stat(name) {
            Ok(stat) => Ok(Some(stat)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn own(&self) -> io::Result<Stat> {
        Ok(fstat(&self.fd)?)
    }

    /// In the same order each time.
    pub(crate) fn names(&self) -> io::Result<Vec<OsString>> {
        let mut names = Vec::new();
        for entry in Dir::read_from(&self.fd)? {
            let entry = entry?;
            let name = entry.file_name().to_bytes();
            if name != b"." && name != b".." {
                names.push(OsStr::from_bytes(name).to_os_string());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Its names count only after this, when the power goes.
    pub(crate) fn sync(&self) -> io::Result<()> {
        match fsync(&self.fd) {
            // Some file systems, mostly those of other computers, know nothing of it.
            Ok(()) | Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP | Errno::BADF | Errno::ROFS) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

pub(crate) fn kind(stat: &Stat) -> FileType {
    FileType::from_raw_mode(stat.st_mode)
}

pub(crate) fn is_folder(stat: &Stat) -> bool {
    kind(stat) == FileType::Directory
}

pub(crate) fn is_same(one: &Stat, other: &Stat) -> bool {
    (one.st_dev, one.st_ino) == (other.st_dev, other.st_ino)
}

/// What all names of one file have in common.
#[allow(clippy::unnecessary_cast)]
pub(crate) fn key(stat: &Stat) -> (u64, u64) {
    (stat.st_dev as u64, stat.st_ino as u64)
}

/// By which one sees that nobody has changed a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    disk: u64,
    number: u64,
    size: i64,
    written: (i64, i64),
    changed: (i64, i64),
    has_names: bool,
}

// The parts of these have other widths on other processors.
#[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
impl Stamp {
    pub(crate) fn of(stat: &Stat) -> Self {
        Self {
            disk: stat.st_dev as u64,
            number: stat.st_ino as u64,
            size: stat.st_size as i64,
            written: (stat.st_mtime as i64, stat.st_mtime_nsec as i64),
            changed: (stat.st_ctime as i64, stat.st_ctime_nsec as i64),
            has_names: stat.st_nlink as u64 > 1,
        }
    }

    pub(crate) fn is_same_one(&self, stat: &Stat) -> bool {
        let now = Self::of(stat);
        (self.disk, self.number) == (now.disk, now.number)
    }

    /// Nobody has changed it since.
    pub(crate) fn is_still(&self, stat: &Stat) -> bool {
        let now = Self::of(stat);
        // When one of several names goes, that is a change of the others as well.
        let is_untouched = self.has_names || self.changed == now.changed;
        self.is_same_one(stat) && self.size == now.size && self.written == now.written && is_untouched
    }
}

/// Whether one is so like the other that a copy was finished before. Some disks for cameras keep only every second one.
#[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
pub(crate) fn is_alike(one: &Stat, other: &Stat) -> bool {
    let away = (one.st_mtime as i64 - other.st_mtime as i64).abs();
    kind(one) == kind(other) && one.st_size == other.st_size && away <= 2
}

#[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
pub(crate) fn there(path: PathBuf, stat: &Stat) -> There {
    let seconds = u64::try_from(stat.st_mtime as i64).ok();
    let time: Option<SystemTime> = seconds.and_then(|it| UNIX_EPOCH.checked_add(Duration::from_secs(it)));
    There { path, is_folder: is_folder(stat), size: size_of(stat), time }
}

pub(crate) fn size_of(stat: &Stat) -> u64 {
    u64::try_from(stat.st_size).unwrap_or_default()
}
