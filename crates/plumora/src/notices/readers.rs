//! Reads the files that messages name as their pictures. A file can lie in a folder of another computer or of
//! a program, and to open it there can take for ever. So helpers do it, and only their own message waits.

use super::picture::Small;
use super::store::Message;
use crate::notice;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// So long a message waits for its picture. Then it comes without.
const LONGEST: Duration = Duration::from_secs(3);
/// So many files are read at once. A helper that hangs counts until it is back.
const MOST: usize = 4;

type Read = fn(&[PathBuf]) -> Option<Small>;

/// What a helper has found, once it is done.
#[derive(Clone)]
struct Job {
    began: Instant,
    /// Stays there: a helper that has found something is one that is back.
    found: Arc<Mutex<Option<Option<Small>>>>,
}

impl Job {
    fn open(&self) -> MutexGuard<'_, Option<Option<Small>>> {
        self.found.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn is_late(&self) -> bool {
        self.began.elapsed() >= LONGEST
    }
}

struct Waiting {
    /// The message, and which one with this number.
    of: (u32, u64),
    files: Vec<PathBuf>,
    /// Nothing while all helpers have something to do.
    job: Option<Job>,
}

/// What a message gets.
#[derive(Debug, PartialEq)]
pub enum Got {
    Picture(Option<Small>),
    /// A helper looks for it.
    Later,
}

pub struct Readers {
    read: Read,
    jobs: Vec<Job>,
    waiting: Vec<Waiting>,
}

impl Default for Readers {
    fn default() -> Self {
        Self::new(|files| files.iter().find_map(|file| Small::from_file(file)))
    }
}

impl Readers {
    fn new(read: Read) -> Self {
        Self { read, jobs: Vec::new(), waiting: Vec::new() }
    }

    /// The picture that a message names, or `Later`. Whoever has to look again hears `ring`.
    pub fn picture_of(&mut self, message: &Message, ring: impl Fn() + Clone + Send + 'static) -> Got {
        let of = (message.id, message.turn);
        if let Some(place) = self.waiting.iter().position(|waiting| waiting.of == of) {
            let job = self.waiting.remove(place).job;
            return Got::Picture(job.and_then(|job| job.open().clone()).flatten());
        }
        // An empty name is of a message before it was changed.
        let names = message.icons.iter().filter(|name| !name.is_empty());
        let files: Vec<PathBuf> = names.filter_map(|name| notice::file(name)).collect();
        if message.picture.is_some() || files.is_empty() {
            return Got::Picture(None);
        }
        self.waiting.push(Waiting { of, files, job: None });
        self.go_on(ring);
        Got::Later
    }

    /// Whether this message still has to wait.
    pub fn holds(&self, message: &Message) -> bool {
        let waiting = self.waiting.iter().find(|waiting| waiting.of == (message.id, message.turn));
        waiting.is_some_and(|waiting| match &waiting.job {
            Some(job) => !job.is_late() && job.open().is_none(),
            // If all helpers hang, nobody will come.
            None => self.jobs.len() < MOST || self.jobs.iter().any(|job| !job.is_late()),
        })
    }

    /// Forgets the messages that are not there any more.
    pub fn keep(&mut self, is_there: impl Fn(u32, u64) -> bool) {
        self.waiting.retain(|waiting| is_there(waiting.of.0, waiting.of.1));
    }

    /// Gives the next files to the helpers that have time.
    pub fn go_on(&mut self, ring: impl Fn() + Clone + Send + 'static) {
        self.jobs.retain(|job| job.open().is_none());
        for waiting in self.waiting.iter_mut().filter(|waiting| waiting.job.is_none()) {
            if self.jobs.len() >= MOST {
                return;
            }
            let job = Job { began: Instant::now(), found: Arc::default() };
            let (read, files) = (self.read, std::mem::take(&mut waiting.files));
            let (own, ring) = (job.clone(), ring.clone());
            std::thread::spawn(move || {
                // A picture that breaks something is none.
                let found = std::panic::catch_unwind(|| read(&files)).unwrap_or_default();
                *own.open() = Some(found);
                ring();
            });
            self.jobs.push(job.clone());
            waiting.job = Some(job);
        }
    }

    /// How long nothing changes here unless a helper says so.
    pub fn next(&self) -> Option<Duration> {
        if self.waiting.is_empty() {
            return None;
        }
        self.jobs
            .iter()
            .filter(|job| !job.is_late())
            .map(|job| LONGEST - job.began.elapsed().min(LONGEST))
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files below `/hang` never come.
    fn readers() -> Readers {
        Readers::new(|files| {
            while files[0].starts_with("/hang") {
                std::thread::sleep(Duration::from_secs(60));
            }
            assert!(!files[0].starts_with("/broken"));
            Some(Small { side: 1, pixels: vec![0; 4], number: 1 })
        })
    }

    fn message(id: u32, file: &str) -> Message {
        Message { id, icons: [file.to_string(), String::new()], ..Default::default() }
    }

    /// What it gets, and whether that was before the time was over.
    fn get(readers: &mut Readers, message: &Message) -> (Option<Small>, bool) {
        let begin = Instant::now();
        assert_eq!(readers.picture_of(message, || {}), Got::Later);
        while readers.holds(message) {
            readers.go_on(|| {});
            std::thread::sleep(Duration::from_millis(5));
            assert!(begin.elapsed() < LONGEST * 3);
        }
        let Got::Picture(picture) = readers.picture_of(message, || {}) else { panic!("it waits again") };
        (picture, begin.elapsed() < LONGEST)
    }

    #[test]
    fn a_picture_that_hangs_holds_up_only_its_message() {
        let mut readers = readers();
        // One that names no file never waits.
        for name in ["", "mail", "https://a.org/a.png"] {
            assert_eq!(readers.picture_of(&message(1, name), || {}), Got::Picture(None));
        }
        let hung: Vec<Message> = (10..13).map(|id| message(id, "/hang/a.png")).collect();
        for message in &hung {
            assert_eq!(readers.picture_of(message, || {}), Got::Later);
        }
        let (picture, was_quick) = get(&mut readers, &message(2, "/a.png"));
        assert!(picture.is_some() && was_quick && hung.iter().all(|message| readers.holds(message)));
        assert_eq!(get(&mut readers, &message(3, "file:///broken")), (None, true));
        // When the last helper hangs too, others wait until that is sure, and then not at all.
        assert_eq!(get(&mut readers, &message(4, "/hang/b.png")), (None, false));
        assert!(hung.iter().all(|message| !readers.holds(message)));
        assert_eq!(get(&mut readers, &message(5, "/a.png")), (None, true));
        assert_eq!(readers.jobs.len(), MOST);
        // Those that nobody took are forgotten with their messages.
        readers.keep(|_, _| false);
        assert!(readers.waiting.is_empty() && readers.next().is_none());
    }

    #[test]
    fn many_pictures_take_their_turn() {
        let mut readers = readers();
        let all: Vec<Message> = (0..50).map(|id| message(id, "/a.png")).collect();
        for message in &all {
            assert_eq!(readers.picture_of(message, || {}), Got::Later);
        }
        for message in &all {
            while readers.holds(message) {
                readers.go_on(|| {});
                std::thread::sleep(Duration::from_millis(1));
            }
            assert!(matches!(readers.picture_of(message, || {}), Got::Picture(Some(_))));
        }
    }
}
