//! Hears when programs are installed or removed.

use std::collections::HashMap;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};

use rustix::event::epoll;
use rustix::fs::inotify::{self, Event, ReadFlags, Reader, WatchFlags};
use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create, timerfd_settime,
};

use crate::files::programs_in;
use crate::folders::Folders;
use crate::theme::LAST;
use crate::usual::FILES;

/// What comes so soon after the first change belongs to it: an installation writes many files.
const PAUSE: Timespec = Timespec { tv_sec: 0, tv_nsec: 400_000_000 };

/// Tells that the list of programs, or their icons, may be another one.
///
/// Wait until its file descriptor can be read, and then ask [`changed`](Self::changed). Make it before the first look
/// at the programs, so that nothing is missed between the two.
pub struct Changes {
    /// Can be read when one of the other two can.
    any: OwnedFd,
    watch: OwnedFd,
    /// Runs from the first change until it is told.
    timer: OwnedFd,
    is_running: bool,
    applications: Vec<PathBuf>,
    icons: Vec<PathBuf>,
    /// The files in which somebody chooses programs.
    choices: Vec<PathBuf>,
    watched: HashMap<i32, Interest>,
}

/// What counts in a folder.
#[derive(Default)]
struct Interest {
    /// The files of programs, and folders with more of them.
    programs: bool,
    everything: bool,
    /// A folder that is not there yet, or one on the way to it. Also files that count here.
    awaited: Vec<Vec<u8>>,
}

impl Changes {
    pub fn new(folders: &Folders) -> io::Result<Self> {
        let watch = inotify::init(inotify::CreateFlags::CLOEXEC | inotify::CreateFlags::NONBLOCK)?;
        let timer = timerfd_create(TimerfdClockId::Monotonic, TimerfdFlags::CLOEXEC | TimerfdFlags::NONBLOCK)?;
        let any = epoll::create(epoll::CreateFlags::CLOEXEC)?;
        for one in [&watch, &timer] {
            epoll::add(&any, one, epoll::EventData::new_u64(0), epoll::EventFlags::IN)?;
        }
        // The icons of a program often come after its file. Whoever installs them renews the index in this folder.
        let icons = folders.icons().iter().map(|it| it.join(LAST)).collect();
        let applications = folders.applications().collect();
        let choices = FILES.iter().flat_map(|name| folders.defaults(name)).collect();
        let watched = HashMap::new();
        let mut changes = Self { any, watch, timer, is_running: false, applications, icons, choices, watched };
        changes.watch()?;
        Ok(changes)
    }

    /// Whether something has changed since the last time. Several changes shortly after each other are one, which is
    /// told a moment after the first. Never waits. After an error later changes may not be heard.
    pub fn changed(&mut self) -> io::Result<bool> {
        if self.hears()? && !self.is_running {
            let time = Itimerspec { it_interval: Timespec { tv_sec: 0, tv_nsec: 0 }, it_value: PAUSE };
            timerfd_settime(&self.timer, TimerfdTimerFlags::empty(), &time)?;
            self.is_running = true;
        }
        match rustix::io::read(&self.timer, &mut [0; 8]) {
            Ok(_) => self.is_running = false,
            Err(Errno::AGAIN | Errno::INTR) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
        // Before the caller looks at the programs, so that what comes into a new folder later is heard.
        self.watch()?;
        Ok(true)
    }

    /// Takes everything that was heard, and says whether some of it counts.
    fn hears(&self) -> io::Result<bool> {
        let mut space = [MaybeUninit::uninit(); 4096];
        let mut reader = Reader::new(&self.watch, &mut space);
        let mut counts = false;
        loop {
            match reader.next() {
                Ok(event) => counts |= self.counts(&event),
                Err(Errno::AGAIN) => return Ok(counts),
                Err(Errno::INTR) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }

    fn counts(&self, event: &Event) -> bool {
        let what = event.events();
        if what.contains(ReadFlags::QUEUE_OVERFLOW) {
            return true;
        }
        let Some(interest) = self.watched.get(&event.wd()) else { return false };
        if what.intersects(ReadFlags::DELETE_SELF | ReadFlags::MOVE_SELF | ReadFlags::UNMOUNT) {
            return true;
        }
        let Some(name) = event.file_name().map(|it| it.to_bytes()) else { return false };
        interest.everything
            || interest.programs && (what.contains(ReadFlags::ISDIR) || name.ends_with(b".desktop"))
            || interest.awaited.iter().any(|it| it == name)
    }

    /// Watches the folders that are there now, and no others.
    fn watch(&mut self) -> io::Result<()> {
        let before = std::mem::take(&mut self.watched);
        // A folder can come while we look. One that nobody may read is always there, and does not keep us.
        for _ in 0..3 {
            self.watched.clear();
            if self.watch_once()? {
                break;
            }
        }
        for old in before.keys().filter(|it| !self.watched.contains_key(it)) {
            // It is gone already if its folder is.
            let _ = inotify::remove_watch(&self.watch, *old);
        }
        Ok(())
    }

    /// Whether nothing came between.
    fn watch_once(&mut self) -> io::Result<bool> {
        let mut is_whole = true;
        for folder in self.applications.clone() {
            let (mut is_there, mut wrong) = (false, None);
            programs_in(&folder, &mut |inner| match self.add(inner) {
                Ok(Some(interest)) => {
                    interest.programs = true;
                    is_there |= inner == folder;
                }
                Ok(None) => {}
                Err(error) => wrong = Some(error),
            });
            if let Some(error) = wrong {
                return Err(error);
            }
            is_whole &= is_there || self.await_folder(&folder)?;
        }
        for file in self.choices.clone() {
            let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else { continue };
            match self.add(folder)? {
                Some(interest) => interest.awaited.push(name.as_encoded_bytes().to_vec()),
                None => is_whole &= self.await_folder(folder)?,
            }
        }
        for folder in self.icons.clone() {
            match self.add(&folder)? {
                Some(interest) => interest.everything = true,
                None => is_whole &= self.await_folder(&folder)?,
            }
        }
        Ok(is_whole)
    }

    /// Nothing if there is no such folder, or none that we may read.
    fn add(&mut self, folder: &Path) -> io::Result<Option<&mut Interest>> {
        // The same for all, because two ways to one folder are one watch.
        let flags = WatchFlags::CREATE
            | WatchFlags::CLOSE_WRITE
            | WatchFlags::MOVED_FROM
            | WatchFlags::MOVED_TO
            | WatchFlags::DELETE
            | WatchFlags::DELETE_SELF
            | WatchFlags::MOVE_SELF
            | WatchFlags::ONLYDIR;
        match inotify::add_watch(&self.watch, folder, flags) {
            Ok(watch) => Ok(Some(self.watched.entry(watch).or_default())),
            Err(Errno::NOENT | Errno::NOTDIR | Errno::ACCESS | Errno::LOOP | Errno::NAMETOOLONG) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Watches the nearest folder above one that is not there. Whether it is still not there.
    fn await_folder(&mut self, folder: &Path) -> io::Result<bool> {
        let mut below = folder;
        while let (Some(above), Some(name)) = (below.parent(), below.file_name()) {
            if let Some(interest) = self.add(above)? {
                interest.awaited.push(name.as_encoded_bytes().to_vec());
                return Ok(!below.is_dir());
            }
            below = above;
        }
        Ok(true)
    }
}

impl AsFd for Changes {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.any.as_fd()
    }
}
