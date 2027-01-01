//! Reads what a side of the window shows, and follows it. Never in the window itself: a folder can be on another computer
//! that does not answer.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use plumora_files::{Ears, lying, trashes};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::bell::Bell;
use crate::entry::{Entry, Place, is_wanted, read, words_of};

/// What comes so soon after the first change belongs to it.
const PAUSE: Duration = Duration::from_millis(120);
/// Without a word about changes it is read again from time to time, such as on another computer.
const AGAIN: Duration = Duration::from_secs(20);
/// So often somebody hears what was found.
const TOLD: Duration = Duration::from_millis(200);
/// More is not shown of what was found.
const MOST_FOUND: usize = 20_000;

#[derive(Debug)]
pub struct Seen {
    pub entries: Vec<Entry>,
    pub wrong: Option<ErrorKind>,
    /// Nothing more comes, until something changes.
    pub is_whole: bool,
}

pub struct Reader {
    comes: Receiver<Seen>,
    stops: Arc<AtomicBool>,
    /// Wakes the other side.
    wake: Option<Bell>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
        self.wake.iter().for_each(Bell::ring);
    }
}

impl Reader {
    pub fn new(place: Place, bell: Bell) -> Self {
        let ((tell, comes), stops) = (channel(), Arc::new(AtomicBool::new(false)));
        let wake = Bell::new().ok();
        let (is_over, woken) = (Arc::clone(&stops), wake.clone());
        let work = Work { tell, bell, stops: is_over, wake: woken };
        _ = thread::Builder::new().name("folder".into()).spawn(move || work.run(&place));
        Self { comes, stops, wake }
    }

    /// The newest.
    pub fn take(&self) -> Option<Seen> {
        self.comes.try_iter().last()
    }

    /// Reads it again at once.
    pub fn again(&self) {
        self.wake.iter().for_each(Bell::ring);
    }
}

struct Work {
    tell: Sender<Seen>,
    bell: Bell,
    stops: Arc<AtomicBool>,
    wake: Option<Bell>,
}

impl Work {
    fn run(&self, place: &Place) {
        let mut last = None;
        while !self.stops.load(Ordering::Relaxed) {
            // Before the look at the folder, so that nothing is missed between the two.
            let (ears, seen) = match place {
                Place::Folder(folder) => (Ears::new(Some(folder), None).ok(), self.folder(folder)),
                Place::Trash => {
                    let all = trashes();
                    let home = all.first().map(|trash| trash.join("files"));
                    let entries = lying(&all).into_iter().map(Entry::of_trash).collect();
                    (Ears::new(home.as_deref(), None).ok(), Seen { entries, wrong: None, is_whole: true })
                }
                Place::Found(folder, text) => (None, self.find(folder, text)),
            };
            let known = (seen.wrong, seen.entries.clone());
            if last.as_ref() != Some(&known) {
                last = Some(known);
                if !self.say(seen) {
                    return;
                }
            }
            self.wait(ears.as_ref(), matches!(place, Place::Found(..)));
        }
    }

    fn say(&self, seen: Seen) -> bool {
        let is_heard = self.tell.send(seen).is_ok();
        self.bell.ring();
        is_heard
    }

    fn folder(&self, folder: &Path) -> Seen {
        match read(folder) {
            Ok(entries) => Seen { entries, wrong: None, is_whole: true },
            Err(error) => Seen { entries: Vec::new(), wrong: Some(error.kind()), is_whole: true },
        }
    }

    /// Goes through the folders, the nearest first. It follows no links, and so it ends.
    fn find(&self, top: &Path, text: &str) -> Seen {
        let words = words_of(text);
        let mut found: Vec<Entry> = Vec::new();
        let mut waiting = std::collections::VecDeque::from([top.to_path_buf()]);
        let (mut told, mut count) = (Instant::now(), 0);
        while let Some(folder) = waiting.pop_front() {
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                if self.stops.load(Ordering::Relaxed) || found.len() >= MOST_FOUND {
                    break;
                }
                let path: PathBuf = entry.path();
                if is_wanted(&entry.file_name(), &words) {
                    found.push(Entry::found(path.clone(), top));
                }
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    waiting.push_back(path);
                }
            }
            if self.stops.load(Ordering::Relaxed) || found.len() >= MOST_FOUND {
                break;
            }
            if told.elapsed() > TOLD && found.len() > count {
                (told, count) = (Instant::now(), found.len());
                if !self.say(Seen { entries: found.clone(), wrong: None, is_whole: false }) {
                    break;
                }
            }
        }
        Seen { entries: found, wrong: None, is_whole: true }
    }

    /// Until something has changed, somebody wants it again, or nobody wants it any more.
    fn wait(&self, ears: Option<&Ears>, is_still: bool) {
        let Some(wake) = &self.wake else { return thread::sleep(AGAIN) };
        let until = Instant::now() + AGAIN;
        let mut files = vec![PollFd::from_borrowed_fd(wake.file(), PollFlags::IN)];
        let heard = ears.map(Ears::bell);
        files.extend(heard.map(|heard| PollFd::from_borrowed_fd(heard, PollFlags::IN)));
        loop {
            let left = until.saturating_duration_since(Instant::now());
            // What was found does not change under the hands of somebody who looks at it.
            let left = (!is_still).then(|| Timespec { tv_sec: left.as_secs().cast_signed(), tv_nsec: 0 });
            match poll(&mut files, left.as_ref()) {
                Err(Errno::INTR) => {}
                _ => break,
            }
        }
        let is_woken = !files[0].revents().is_empty();
        wake.hush();
        if !is_woken {
            thread::sleep(PAUSE);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::{Reader, Seen};
    use crate::bell::Bell;
    use crate::entry::Place;
    use crate::testing::Disk;

    fn next(reader: &Reader, is: impl Fn(&Seen) -> bool) -> Seen {
        let begun = Instant::now();
        loop {
            if let Some(seen) = reader.take().filter(&is) {
                return seen;
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_folder_is_followed() {
        let disk = Disk::new("reader");
        let reader = Reader::new(Place::Folder(disk.0.clone()), Bell::new().unwrap());
        assert!(next(&reader, |_| true).entries.is_empty());
        fs::write(disk.path("a"), "").unwrap();
        assert_eq!(next(&reader, |seen| !seen.entries.is_empty()).entries[0].title, "a");
        fs::remove_dir_all(&disk.0).unwrap();
        assert!(next(&reader, |seen| seen.wrong.is_some()).entries.is_empty());
    }

    #[test]
    fn what_lies_deep_is_found_and_links_are_not_followed() {
        let disk = Disk::new("find");
        fs::create_dir_all(disk.path("a/b/c")).unwrap();
        for name in ["a/b/c/My Trip.txt", "trip", "a/other"] {
            fs::write(disk.path(name), "").unwrap();
        }
        std::os::unix::fs::symlink(&disk.0, disk.path("a/b/round")).unwrap();
        let reader = Reader::new(Place::Found(disk.0.clone(), "TRIP".into()), Bell::new().unwrap());
        let seen = next(&reader, |seen| seen.is_whole);
        let all: Vec<_> = seen.entries.iter().map(|it| (it.title.as_str(), it.note.as_str())).collect();
        assert_eq!(all, [("trip", ""), ("My Trip.txt", "a/b/c")]);
    }
}
