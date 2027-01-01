//! Hears when another program writes into the calendars.

use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;

use rustix::fs::inotify::{self, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;

pub struct Watch {
    file: OwnedFd,
    watched: Vec<i32>,
}

impl Watch {
    pub fn new() -> io::Result<Self> {
        let file = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
        Ok(Self { file, watched: Vec::new() })
    }

    /// These from now on. For one that is not there it is the nearest one above.
    pub fn follow(&mut self, folders: &[PathBuf]) {
        let flags = WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::DELETE
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF
            | WatchFlags::ONLYDIR;
        let add = |folder: &PathBuf| folder.ancestors().find_map(|it| inotify::add_watch(&self.file, it, flags).ok());
        let watched: Vec<i32> = folders.iter().filter_map(add).collect();
        for old in self.watched.iter().filter(|old| !watched.contains(old)) {
            // It is gone already if its folder is.
            let _ = inotify::remove_watch(&self.file, *old);
        }
        self.watched = watched;
    }

    /// Takes all that was heard, and says whether it can be about a calendar.
    pub fn take(&self) -> bool {
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&self.file, &mut space);
        let mut counts = false;
        loop {
            match reader.next() {
                // That a watch has ended is known already.
                Ok(event) => counts |= !event.events().contains(ReadFlags::IGNORED),
                Err(Errno::INTR) => {}
                Err(_) => return counts,
            }
        }
    }
}

impl AsFd for Watch {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}
