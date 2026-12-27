//! Copies one file or a whole folder.

use super::{ENTRY, Progress};
use rustix::fs::{
    self as sys, AtFlags, CWD, FileType, Mode, OFlags, SeekFrom, Timespec, Timestamps, XattrFlags,
};
use rustix::io::Errno;
use std::ffi::OsString;
use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{ErrorKind, Read, Result, Write};
use std::os::unix::fs::{
    DirBuilderExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt, symlink,
};
use std::path::{Path, PathBuf};

/// So much is copied at once. Somebody who wants to stop waits as long as this takes.
const PART: u64 = 4 << 20;

/// What tells whether a file is still the one that was copied.
type Stamp = (u64, u64, i64, i64);

fn stamp(data: &Metadata) -> Stamp {
    (data.dev(), data.len(), data.mtime(), data.mtime_nsec())
}

/// FAT and exFAT. A file there gets another number as soon as the kernel has forgotten the old one.
fn has_no_numbers(path: &Path) -> bool {
    sys::statfs(path).is_ok_and(|disk| matches!(disk.f_type as u64, 0x4D44 | 0x2011_BAB0))
}

/// The names in a folder. It is not kept open: a deep one would need more files than a program may have.
fn names_in(folder: &Path) -> Result<Vec<OsString>> {
    folder.read_dir()?.map(|entry| Ok(entry?.file_name())).collect()
}

enum Next {
    Look(PathBuf, PathBuf),
    /// Everything in the folder is copied.
    Leave(PathBuf, PathBuf, Metadata),
}

pub struct Copier<'a> {
    progress: &'a Progress,
    /// What was copied, everything in a folder before the folder itself.
    copied: Vec<(PathBuf, Metadata)>,
    /// For what the kernel does not copy by itself.
    space: Vec<u8>,
    /// The numbers of the folder that is made.
    own: Option<(u64, u64)>,
    /// Tells other programs that the copy is still written.
    lock: Option<File>,
    pub has_removed: bool,
}

impl<'a> Copier<'a> {
    pub fn new(progress: &'a Progress) -> Self {
        Self { progress, copied: Vec::new(), space: Vec::new(), own: None, lock: None, has_removed: false }
    }

    /// The new one must not be there. If this fails, a part of it can be.
    pub fn copy(&mut self, from: &Path, to: &Path) -> Result<()> {
        // One after the other, and not each folder within that above it: there can be thousands.
        let mut next = vec![Next::Look(from.to_path_buf(), to.to_path_buf())];
        while let Some(step) = next.pop() {
            let (from, to) = match step {
                Next::Look(from, to) => (from, to),
                Next::Leave(from, to, data) => {
                    self.finish(from, &to, data);
                    continue;
                }
            };
            let data = match from.symlink_metadata() {
                // It has just gone.
                Err(error) if error.kind() == ErrorKind::NotFound && self.own.is_some() => continue,
                data => data?,
            };
            self.progress.go_on(ENTRY)?;
            if !data.is_dir() {
                self.copy_this(&from, &to, &data)?;
                self.finish(from, &to, data);
                continue;
            }
            if self.own == Some((data.dev(), data.ino())) {
                // The same folder can be there twice, and only here one sees that it goes into itself.
                return Err(ErrorKind::InvalidInput.into());
            }
            std::fs::DirBuilder::new().mode(0o700).create(&to)?;
            if self.own.is_none() {
                self.hold(File::open(&to));
                let new = to.symlink_metadata()?;
                self.own = Some((new.dev(), new.ino()));
            }
            let names = names_in(&from)?;
            let inside: Vec<Next> =
                names.into_iter().map(|name| Next::Look(from.join(&name), to.join(&name))).collect();
            next.push(Next::Leave(from, to, data));
            next.extend(inside);
        }
        Ok(())
    }

    /// Not every disk knows locks, and a copy is a good one without them.
    fn hold(&mut self, file: Result<File>) {
        self.lock = file.ok().filter(|file| file.try_lock().is_ok());
    }

    fn finish(&mut self, from: PathBuf, to: &Path, data: Metadata) {
        keep_marks(&from, to, &data);
        self.copied.push((from, data));
    }

    /// Everything but a folder.
    fn copy_this(&mut self, from: &Path, to: &Path, data: &Metadata) -> Result<()> {
        let kind = data.file_type();
        if kind.is_symlink() {
            symlink(from.read_link()?, to)
        } else if kind.is_file() {
            self.copy_contents(from, to)
        } else if kind.is_fifo() || kind.is_socket() {
            let kind = if kind.is_fifo() { FileType::Fifo } else { FileType::Socket };
            Ok(sys::mknodat(CWD, to, kind, Mode::RUSR | Mode::WUSR, 0)?)
        } else {
            Err(ErrorKind::Unsupported.into())
        }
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
        if self.own.is_none() {
            self.hold(target.try_clone());
        }
        let size = data.len();
        if size == 0 {
            // Some files of the kernel say so and have something in them all the same.
            std::io::copy(&mut (&source).take(PART), &mut target)?;
            return target.flush();
        }
        // What is behind the end looks like a hole.
        let is_shorter = |at: u64| source.metadata().is_ok_and(|now| now.len() < at);
        let mut at = 0;
        while at < size {
            // The holes in a file need no room, and stay holes.
            let (begin, end) = match sys::seek(&source, SeekFrom::Data(at)) {
                Ok(begin) => (begin, sys::seek(&source, SeekFrom::Hole(begin)).unwrap_or(size).min(size)),
                Err(Errno::NXIO) if is_shorter(size) => return Err(ErrorKind::ResourceBusy.into()),
                Err(Errno::NXIO) => (size, size),
                Err(_) => (at, size),
            };
            self.progress.go_on(begin.min(size) - at)?;
            at = begin.min(size);
            while at < end {
                let count = self.copy_part(&source, &target, at, (end - at).min(PART))?;
                if count == 0 && is_shorter(at) {
                    return Err(ErrorKind::ResourceBusy.into());
                }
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
    pub fn remove_sources(&mut self) -> Result<()> {
        let mut first = Ok(());
        for (path, data) in &self.copied {
            let removed = path.symlink_metadata().and_then(|now| {
                if data.is_dir() {
                    std::fs::remove_dir(path)
                } else if stamp(&now) == stamp(data) && (now.ino() == data.ino() || has_no_numbers(path)) {
                    std::fs::remove_file(path)
                } else {
                    Err(ErrorKind::ResourceBusy.into())
                }
            });
            self.has_removed |= removed.is_ok();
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
    // Without the rights of single persons their part would go to the whole group.
    let is_wanted = |name: &&[u8]| name.starts_with(b"user.") || name.starts_with(b"system.posix_acl_");
    for name in names[..length].split(|byte| *byte == 0).filter(is_wanted) {
        if let Ok(length) = sys::lgetxattr(from, name, &mut value[..]) {
            _ = sys::lsetxattr(to, name, &value[..length], XattrFlags::empty());
        }
    }
}

/// How much there is to do for a file, or for everything in a folder.
pub fn size_of(path: &Path, progress: &Progress) -> u64 {
    let (mut size, mut next) = (0, vec![path.to_path_buf()]);
    while let Some(path) = next.pop() {
        let Ok(data) = path.symlink_metadata() else { continue };
        size += ENTRY + if data.is_file() { data.len() } else { 0 };
        if data.is_dir() && progress.go_on(0).is_ok() {
            next.extend(names_in(&path).unwrap_or_default().into_iter().map(|name| path.join(name)));
        }
    }
    size
}

/// Waits until the disk has everything.
pub fn write_out(folder: &Path) -> Result<()> {
    Ok(sys::syncfs(File::open(folder)?)?)
}

/// Removes a copy that has not become complete. It can have folders in which nobody may write.
pub fn remove_own(path: &Path) {
    let (mut next, mut folders) = (vec![path.to_path_buf()], Vec::new());
    while let Some(path) = next.pop() {
        let Ok(data) = path.symlink_metadata() else { continue };
        if data.is_dir() {
            _ = std::fs::set_permissions(&path, Permissions::from_mode(0o700));
            next.extend(names_in(&path).unwrap_or_default().into_iter().map(|name| path.join(name)));
            folders.push(path);
        } else {
            _ = std::fs::remove_file(path);
        }
    }
    folders.iter().rev().for_each(|folder| _ = std::fs::remove_dir(folder));
}
