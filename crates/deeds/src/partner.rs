//! Who is asked while something is done, and who hears how far it is.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// What is about to happen. Tests let things go wrong there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// A line of the journal.
    Note,
    /// Something gets another name on the same disk.
    Rename,
    /// A folder is made.
    Folder,
    /// An empty file with a name of its own is made.
    Begin,
    /// A part of a file is written.
    Write,
    /// Its rights and times.
    Dress,
    /// It goes to the disk.
    Sync,
    /// It is read back.
    Check,
    /// What was in the way goes into the trash.
    Trash,
    /// The file gets its name.
    Name,
    /// The names in a folder go to the disk.
    SyncFolder,
    /// An original goes, because its copy is safe.
    Take,
}

/// What something is that has the name already, or wants it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct There {
    pub path: PathBuf,
    pub is_folder: bool,
    pub size: u64,
    pub time: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub new: There,
    pub old: There,
}

impl Conflict {
    /// Both are folders, and replacing means that what is in them comes together.
    pub fn joins(&self) -> bool {
        self.new.is_folder && self.old.is_folder
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// What was there goes into the trash. Two folders become one.
    Replace,
    /// The new one gets another name.
    KeepBoth,
    Skip,
    Stop,
}

/// Something did not work. The original is where it was.
#[derive(Debug)]
pub struct Trouble<'a> {
    pub path: &'a Path,
    pub error: &'a io::Error,
    /// There seems to be too little room for the whole. Nothing was begun, and leaving this out means to try.
    pub is_early: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Again,
    Skip,
    /// This and everything else that goes wrong.
    SkipAll,
    Stop,
}

/// How far it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// What is copied now.
    pub path: PathBuf,
    pub bytes: u64,
    /// As far as it is known.
    pub all_bytes: u64,
    pub files: u64,
    pub all_files: u64,
    /// Bytes in a second, lately.
    pub speed: f64,
    /// Everything is there, and is read back.
    pub checks: bool,
}

impl Progress {
    /// From 0 to 1. Nothing if there is nothing to say yet.
    pub fn part(&self) -> Option<f32> {
        let part = |is: u64, all: u64| (all > 0).then(|| (is as f64 / all as f64).min(1.0) as f32);
        part(self.bytes, self.all_bytes).or_else(|| part(self.files, self.all_files))
    }

    pub fn left(&self) -> Option<Duration> {
        let bytes = self.all_bytes.checked_sub(self.bytes).filter(|_| self.speed > 1.0 && self.all_bytes > 0)?;
        Some(Duration::from_secs_f64((bytes as f64 / self.speed).min(1e7)))
    }
}

/// Answers what comes up, and hears of the progress. It may take its time.
pub trait Partner {
    /// With the answer, whether it counts for all others as well.
    fn conflict(&mut self, conflict: &Conflict) -> (Answer, bool);
    fn trouble(&mut self, trouble: &Trouble<'_>) -> Choice;
    fn tell(&mut self, _: &Progress) {}
    /// An error here counts as if the step itself had gone wrong.
    fn before(&mut self, _: Step, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

/// Holds a job or stops it, from anywhere.
#[derive(Clone, Debug, Default)]
pub struct Control(Arc<(AtomicU8, Mutex<()>, Condvar)>);

const GOES: u8 = 0;
const WAITS: u8 = 1;
const STOPS: u8 = 2;

impl Control {
    pub fn pause(&self) {
        _ = self.0.0.compare_exchange(GOES, WAITS, Ordering::SeqCst, Ordering::SeqCst);
    }

    pub fn go_on(&self) {
        _ = self.0.0.compare_exchange(WAITS, GOES, Ordering::SeqCst, Ordering::SeqCst);
        self.wake();
    }

    pub fn stop(&self) {
        self.0.0.store(STOPS, Ordering::SeqCst);
        self.wake();
    }

    pub fn is_paused(&self) -> bool {
        self.0.0.load(Ordering::SeqCst) == WAITS
    }

    pub fn is_stopped(&self) -> bool {
        self.0.0.load(Ordering::SeqCst) == STOPS
    }

    fn wake(&self) {
        // Nobody can begin to wait between the word and the bell.
        drop(self.0.1.lock().unwrap_or_else(PoisonError::into_inner));
        self.0.2.notify_all();
    }

    /// Waits as long as it is held, and says whether it goes on.
    pub(crate) fn passes(&self) -> bool {
        let mut guard = self.0.1.lock().unwrap_or_else(PoisonError::into_inner);
        while self.is_paused() {
            guard = self.0.2.wait(guard).unwrap_or_else(PoisonError::into_inner);
        }
        !self.is_stopped()
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use super::{Control, Progress};

    #[test]
    fn a_job_is_held_and_goes_on() {
        let control = Control::default();
        assert!(control.passes());
        control.pause();
        let other = control.clone();
        let waits = thread::spawn(move || other.passes());
        thread::sleep(Duration::from_millis(50));
        assert!(!waits.is_finished());
        control.go_on();
        assert!(waits.join().unwrap());
        control.stop();
        control.go_on();
        assert!(!control.passes() && control.is_stopped());
    }

    #[test]
    fn the_progress_is_a_part_of_the_whole() {
        let mut progress = Progress::default();
        assert_eq!((progress.part(), progress.left()), (None, None));
        (progress.files, progress.all_files) = (1, 4);
        assert_eq!(progress.part(), Some(0.25));
        (progress.bytes, progress.all_bytes, progress.speed) = (50, 100, 25.0);
        assert_eq!((progress.part(), progress.left()), (Some(0.5), Some(Duration::from_secs(2))));
        progress.bytes = 900;
        assert_eq!((progress.part(), progress.left()), (Some(1.0), None));
    }
}
