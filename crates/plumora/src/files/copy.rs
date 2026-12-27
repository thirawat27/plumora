//! Copies one file or a whole folder.

use super::{ENTRY, Progress};
use rustix::fs::{
    self as sys, AtFlags, CWD, FileType, Mode, OFlags, SeekFrom, Timespec, Timestamps, XattrFlags,
};
use rustix::io::Errno;
use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{ErrorKind, Read, Result, Write};
use std::os::unix::fs::{
    DirBuilderExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt, symlink,
};
use std::path::{Path, PathBuf};

/// So much is copied at once. Somebody who wants to stop waits as long as this takes.
const PART: u64 = 4 << 20;

/// What tells whether a file is still the one that was copied.
type Stamp = (u64, u64, u64, i64, i64);

fn stamp(data: &Metadata) -> Stamp {
    (data.dev(), data.ino(), data.len(), data.mtime(), data.mtime_nsec())
}

pub struct Copier<'a> {
    progress: &'a Progress,
    /// What was copied, everything in a folder before the folder itself.
    copied: Vec<(PathBuf, Metadata)>,
    /// For what the kernel does not copy by itself.
    space: Vec<u8>,
}

impl<'a> Copier<'a> {
    pub fn new(progress: &'a Progress) -> Self {
        Self { progress, copied: Vec::new(), space: Vec::new() }
    }

    /// The new one must not be there. If this fails, a part of it can be.
    pub fn copy(&mut self, from: &Path, to: &Path) -> Result<()> {
        let data = from.symlink_metadata()?;
        self.copy_this(from, to, data)
    }

    fn copy_this(&mut self, from: &Path, to: &Path, data: Metadata) -> Result<()> {
        self.progress.go_on(ENTRY)?;
        let kind = data.file_type();
        if kind.is_dir() {
            std::fs::DirBuilder::new().mode(0o700).create(to)?;
            for entry in from.read_dir()? {
                let entry = entry?;
                let from = entry.path();
                match from.symlink_metadata() {
                    Ok(data) => self.copy_this(&from, &to.join(entry.file_name()), data)?,
                    // It has just gone.
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                }
            }
        } else if kind.is_symlink() {
            symlink(from.read_link()?, to)?;
        } else if kind.is_file() {
            self.copy_contents(from, to)?;
        } else if kind.is_fifo() || kind.is_socket() {
            let kind = if kind.is_fifo() { FileType::Fifo } else { FileType::Socket };
            sys::mknodat(CWD, to, kind, Mode::RUSR | Mode::WUSR, 0)?;
        } else {
            return Err(ErrorKind::Unsupported.into());
        }
        keep_marks(from, to, &data);
        self.copied.push((from.to_path_buf(), data));
        Ok(())
    }

    fn copy_contents(&mut self, from: &Path, to: &Path) -> Result<()> {
        // It can have become a link or a pipe since somebody looked, and that would lead elsewhere or wait.
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let source = File::from(sys::open(from, flags, Mode::empty())?);
        let data = source.metadata()?;
        if !data.is_file() {
            return Err(ErrorKind::Unsupported.into());
        }
        let mut target = OpenOptions::new().write(true).create_new(true).mode(0o600).open(to)?;
        let size = data.len();
        if size == 0 {
            // Some files of the kernel say so and have something in them all the same.
            std::io::copy(&mut (&source).take(PART), &mut target)?;
            return target.flush();
        }
        let mut at = 0;
        while at < size {
            // The holes in a file need no room, and stay holes.
            let (begin, end) = match sys::seek(&source, SeekFrom::Data(at)) {
                Ok(begin) => (begin, sys::seek(&source, SeekFrom::Hole(begin)).unwrap_or(size).min(size)),
                Err(Errno::NXIO) => (size, size),
                Err(_) => (at, size),
            };
            self.progress.go_on(begin.min(size) - at)?;
            at = begin.min(size);
            while at < end {
                let count = self.copy_part(&source, &target, at, (end - at).min(PART))?;
                if count == 0 {
                    // Somebody has made it shorter.
                    return target.set_len(at);
                }
                at += count;
                self.progress.go_on(count)?;
            }
        }
        target.set_len(size)
    }

    fn copy_part(&mut self, source: &File, target: &File, at: u64, most: u64) -> Result<u64> {
        let (mut from, mut to) = (at, at);
        match sys::copy_file_range(source, Some(&mut from), target, Some(&mut to), most as usize) {
            Ok(count) if count > 0 => return Ok(count as u64),
            Err(Errno::NOSPC) => return Err(Errno::NOSPC.into()),
            // Not every disk can do that, and some say that there is nothing.
            _ => {}
        }
        self.space.resize(1 << 20, 0);
        let most = (most as usize).min(self.space.len());
        let count = loop {
            match source.read_at(&mut self.space[..most], at) {
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                result => break result?,
            }
        };
        target.write_all_at(&self.space[..count], at)?;
        Ok(count as u64)
    }

    /// After a copy to another disk: removes what was copied, and nothing that is new or has changed since.
    pub fn remove_sources(&self) -> Result<()> {
        let mut first = Ok(());
        for (path, data) in &self.copied {
            let removed = path.symlink_metadata().and_then(|now| {
                if data.is_dir() {
                    std::fs::remove_dir(path)
                } else if stamp(&now) == stamp(data) {
                    std::fs::remove_file(path)
                } else {
                    Err(ErrorKind::ResourceBusy.into())
                }
            });
            if let Err(error) = removed
                && error.kind() != ErrorKind::NotFound
                && first.is_ok()
            {
                first = Err(error);
            }
        }
        first
    }
}

/// Gives the copy the time and the rights of the old one, and what programs have written beside it. A disk
/// that knows no such things has a good copy all the same.
fn keep_marks(from: &Path, to: &Path, data: &Metadata) {
    if !data.is_symlink() {
        copy_notes(from, to);
        // Nobody gets the rights of somebody else by a copy.
        _ = std::fs::set_permissions(to, Permissions::from_mode(data.mode() & 0o777));
    }
    let time = |seconds, nanos| Timespec { tv_sec: seconds, tv_nsec: nanos };
    let times = Timestamps {
        last_access: time(data.atime(), data.atime_nsec()),
        last_modification: time(data.mtime(), data.mtime_nsec()),
    };
    _ = sys::utimensat(CWD, to, &times, AtFlags::SYMLINK_NOFOLLOW);
}

fn copy_notes(from: &Path, to: &Path) {
    let mut names = vec![0_u8; 1 << 16];
    let Ok(length) = sys::llistxattr(from, &mut names[..]) else { return };
    let mut value = vec![0_u8; if length > 0 { 1 << 16 } else { 0 }];
    for name in names[..length].split(|byte| *byte == 0).filter(|name| name.starts_with(b"user.")) {
        if let Ok(length) = sys::lgetxattr(from, name, &mut value[..]) {
            _ = sys::lsetxattr(to, name, &value[..length], XattrFlags::empty());
        }
    }
}

/// How much there is to do for a file, or for everything in a folder.
pub fn size_of(path: &Path, progress: &Progress) -> u64 {
    let Ok(data) = path.symlink_metadata() else { return 0 };
    if !data.is_dir() {
        return ENTRY + if data.is_file() { data.len() } else { 0 };
    }
    if progress.go_on(0).is_err() {
        return ENTRY;
    }
    let entries = path.read_dir().into_iter().flatten().flatten();
    ENTRY + entries.map(|entry| size_of(&entry.path(), progress)).sum::<u64>()
}

/// Waits until the disk has everything.
pub fn write_out(folder: &Path) -> Result<()> {
    Ok(sys::syncfs(File::open(folder)?)?)
}

/// Removes a copy that has not become complete. It can have folders in which nobody may write.
pub fn remove_own(path: &Path) {
    let Ok(data) = path.symlink_metadata() else { return };
    if data.is_dir() {
        _ = std::fs::set_permissions(path, Permissions::from_mode(0o700));
        for entry in path.read_dir().into_iter().flatten().flatten() {
            remove_own(&entry.path());
        }
        _ = std::fs::remove_dir(path);
    } else {
        _ = std::fs::remove_file(path);
    }
}
