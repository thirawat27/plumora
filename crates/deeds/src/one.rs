//! Brings one file to its goal. It gets its name only when all of it is on the disk.

use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;

use plumora_files::{put, trash};
use rustix::fs::{
    AtFlags, FileType, Mode, OFlags, RenameFlags, Stat, fstat, fsync, linkat, mknodat, openat, readlinkat,
    renameat_with, symlinkat, unlinkat, utimensat,
};
use rustix::io::Errno;
use rustix::process::geteuid;

use crate::attributes::{dress, times};
use crate::data::{copy, is_same};
use crate::job::Kind;
use crate::journal::temporary;
use crate::partner::Step;
use crate::place::{Folder, Stamp, key, kind, size_of};
use crate::worker::{Within, Worker};

/// A file that somebody writes into all the time is read so often. Then it is as good as it gets.
const TRIES: usize = 3;

/// How something will be called, and whether what is there goes into the trash for it.
#[derive(Clone, Debug)]
pub(crate) struct Goal {
    pub(crate) name: OsString,
    pub(crate) replaces: bool,
    /// Of the item, if this is its top.
    pub(crate) number: Option<usize>,
}

impl Worker<'_> {
    /// Whatever is no folder. Says by what one sees later that the original has not changed.
    pub(crate) fn copy_one(
        &mut self,
        (from, name): (&Folder, &OsStr),
        is: &Stat,
        (to, goal): (&Folder, &Goal),
    ) -> io::Result<Stamp> {
        let temp = temporary(self.id, &goal.name);
        let done = self.fill((from, name), is, (to, &temp)).and_then(|stamp| {
            self.make_way(to, goal)?;
            self.name((to, &temp), to, goal)?;
            Ok(stamp)
        });
        if done.is_err() {
            _ = unlinkat(&to.fd, &temp, AtFlags::empty());
        }
        done
    }

    fn fill(&mut self, (from, name): (&Folder, &OsStr), is: &Stat, to: (&Folder, &OsStr)) -> io::Result<Stamp> {
        let path = to.0.path.join(to.1);
        match kind(is) {
            FileType::RegularFile => return self.fill_file((from, name), is, to),
            FileType::Symlink => {
                let leads = readlinkat(&from.fd, name, Vec::new())?;
                self.before(Step::Begin, &path)?;
                clear(to)?;
                symlinkat(&*leads, &to.0.fd, to.1)?;
                _ = utimensat(&to.0.fd, to.1, &times(is), AtFlags::SYMLINK_NOFOLLOW);
            }
            FileType::Fifo => {
                self.before(Step::Begin, &path)?;
                clear(to)?;
                mknodat(&to.0.fd, to.1, FileType::Fifo, Mode::from_raw_mode(is.st_mode & 0o777), 0)?;
            }
            _ => return Err(io::Error::new(ErrorKind::Unsupported, "this is a part of a program or a device")),
        }
        Ok(Stamp::of(is))
    }

    fn fill_file(&mut self, (from, name): (&Folder, &OsStr), is: &Stat, to: (&Folder, &OsStr)) -> io::Result<Stamp> {
        let path = from.path.join(name);
        // It could have become a pipe by now, and nobody writes into that.
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let source = openat(&from.fd, name, flags, Mode::empty())?;
        let mut stat = fstat(&source)?;
        if kind(&stat) != FileType::RegularFile {
            return Err(ErrorKind::ResourceBusy.into());
        }
        let several = (stat.st_nlink > 1).then(|| key(&stat));
        if let Some((folder, other)) = several.and_then(|key| self.names.get(&key).cloned())
            && self.before(Step::Begin, &path).is_ok()
            && clear(to).is_ok()
            && let Ok(folder) = Folder::open(&folder)
            && linkat(&folder.fd, &other, &to.0.fd, to.1, AtFlags::empty()).is_ok()
        {
            self.progress.bytes += size_of(is);
            return Ok(Stamp::of(&stat));
        }
        self.before(Step::Begin, &path)?;
        let copied = begin(to)?;
        let before = self.progress.bytes;
        for last in 1..=TRIES {
            self.progress.bytes = before;
            let done = copy(&source, &copied, &mut Within { worker: self, path: &path });
            let now = fstat(&source)?;
            let is_still = Stamp::of(&stat).is_still(&now);
            stat = now;
            match done {
                Ok(()) if is_still => break,
                Err(error) if is_still || error.kind() != ErrorKind::UnexpectedEof => return Err(error),
                // A copy of how it was at some moment is what one can have. But nobody takes the original for that.
                _ if last == TRIES && self.kind == Kind::Copy && done.is_ok() => {
                    self.report.restless.push(path.clone())
                }
                _ if last == TRIES => return Err(io::Error::new(ErrorKind::ResourceBusy, "it changes all the time")),
                _ => {}
            }
        }
        self.before(Step::Dress, &path)?;
        dress(&source, &copied, &stat, self.kind == Kind::Move);
        self.before(Step::Sync, &path)?;
        fsync(&copied)?;
        if self.kind == Kind::Move && !is_same(&source, &copied, &mut Within { worker: self, path: &path })? {
            return Err(io::Error::new(ErrorKind::InvalidData, "the copy is not the same when it is read back"));
        }
        self.progress.checks = false;
        Ok(Stamp::of(&stat))
    }

    /// Whether both have the same in them, or lead to the same place.
    pub(crate) fn compare(&mut self, one: (&Folder, &OsStr), other: (&Folder, &OsStr)) -> io::Result<bool> {
        let (is, path) = (one.0.stat(one.1)?, one.0.path.join(one.1));
        match kind(&is) {
            FileType::RegularFile => {
                let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
                let open = |(folder, name): (&Folder, &OsStr)| openat(&folder.fd, name, flags, Mode::empty());
                let (one, other) = (open(one)?, open(other)?);
                is_same(&one, &other, &mut Within { worker: self, path: &path })
            }
            FileType::Symlink => {
                let leads = |(folder, name): (&Folder, &OsStr)| readlinkat(&folder.fd, name, Vec::new());
                Ok(leads(one)? == leads(other)?)
            }
            _ => Ok(true),
        }
    }

    /// What is in the way goes into the trash, now that the new one is ready.
    pub(crate) fn make_way(&mut self, to: &Folder, goal: &Goal) -> io::Result<()> {
        if !goal.replaces || to.find(&goal.name)?.is_none() {
            return Ok(());
        }
        let path = to.path.join(&goal.name);
        self.before(Step::Trash, &path)?;
        let old = trash(&path).map_err(|error| {
            let text = format!("what is there cannot go into the trash: {error}");
            io::Error::new(error.kind(), text)
        })?;
        self.report.replaced.push(old);
        // From now on whatever is there is the new one.
        goal.number
            .map_or(Ok(()), |number| self.note(&format!("free {number}")))
            .map_err(|_| ErrorKind::Interrupted.into())
    }

    /// Gives it its name, and never one that something else has.
    pub(crate) fn name(&mut self, (from, name): (&Folder, &OsStr), to: &Folder, goal: &Goal) -> io::Result<()> {
        self.before(Step::Name, &to.path.join(&goal.name))?;
        rename((from, name), (to, &goal.name))
    }
}

pub(crate) fn rename((from, name): (&Folder, &OsStr), (to, other): (&Folder, &OsStr)) -> io::Result<()> {
    match renameat_with(&from.fd, name, &to.fd, other, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Some file systems, mostly those of other computers, cannot promise it.
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => put(&from.path.join(name), &to.path.join(other)),
        Err(error) => Err(error.into()),
    }
}

/// What was begun before an interruption goes.
fn clear((to, temp): (&Folder, &OsStr)) -> io::Result<()> {
    match unlinkat(&to.fd, temp, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Goes on with what is there already, if that is really a file of this person alone.
fn begin((to, temp): (&Folder, &OsStr)) -> io::Result<OwnedFd> {
    let flags = OFlags::RDWR | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    if let Ok(known) = openat(&to.fd, temp, flags, Mode::empty()) {
        let is = fstat(&known)?;
        if kind(&is) == FileType::RegularFile && is.st_nlink == 1 && is.st_uid == geteuid().as_raw() {
            return Ok(known);
        }
    }
    clear((to, temp))?;
    Ok(openat(&to.fd, temp, flags | OFlags::CREATE | OFlags::EXCL, Mode::RUSR | Mode::WUSR)?)
}
