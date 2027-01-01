//! What is done with files right now. Each work has a thread of its own, and asks the window when it does not know what
//! to do.

use std::io::ErrorKind;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_deeds::{
    Answer, Choice, Conflict, Control, Deed, Failure, Left, Partner, Progress, Tools, Trouble, Undone, pack,
    throw_away, unpack,
};
use plumora_files::{Trashed, make_folder, numbered};

use crate::bell::Bell;

/// What somebody wants to have done.
pub enum Task {
    Deed(Deed),
    /// It was interrupted before.
    Left(Left),
    /// For good.
    Erase(Vec<Trashed>),
    /// For good, and without the trash.
    Remove(Vec<PathBuf>),
    Pack {
        folder: PathBuf,
        names: Vec<std::ffi::OsString>,
        kind: plumora_deeds::Archive,
        name: std::ffi::OsString,
    },
    /// An empty folder, or an empty file.
    Make {
        folder: PathBuf,
        name: String,
        is_folder: bool,
    },
    Unpack {
        archives: Vec<PathBuf>,
        into: PathBuf,
    },
}

/// Where the opposite of it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    New,
    /// The same, and it gets another name at once.
    Made,
    Undo,
    Redo,
}

pub enum Question {
    Conflict(Conflict),
    Trouble { path: PathBuf, kind: ErrorKind, text: String, is_early: bool },
}

#[derive(Clone, Copy, Debug)]
pub enum Reply {
    Conflict(Answer, bool),
    Trouble(Choice),
}

#[derive(Default)]
struct Told {
    progress: Progress,
    question: Option<Question>,
}

pub struct Work {
    pub number: u64,
    pub is: Is,
    pub control: Control,
    pub began: Instant,
    told: Arc<Mutex<Told>>,
    replies: Sender<Reply>,
    done: Receiver<Undone>,
}

impl Work {
    pub fn progress(&self) -> Progress {
        self.lock().progress.clone()
    }

    /// Something that has to be answered with [`reply`](Self::reply).
    pub fn question<T>(&self, look: impl FnOnce(&Question) -> T) -> Option<T> {
        self.lock().question.as_ref().map(look)
    }

    pub fn asks(&self) -> bool {
        self.lock().question.is_some()
    }

    pub fn reply(&self, reply: Reply) {
        if self.lock().question.take().is_some() {
            _ = self.replies.send(reply);
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Told> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Works {
    pub all: Vec<Work>,
    bell: Bell,
    journals: Option<PathBuf>,
    next: u64,
}

impl Works {
    pub fn new(bell: Bell, journals: Option<PathBuf>) -> Self {
        Self { all: Vec::new(), bell, journals, next: 0 }
    }

    pub fn begin(&mut self, task: Task, is: Is) {
        let (control, told) = (Control::default(), Arc::new(Mutex::new(Told::default())));
        let ((replies, hears), (tell, done)) = (channel(), channel());
        let voice = Voice { told: Arc::clone(&told), hears, bell: self.bell.clone(), control: control.clone() };
        let journals = self.journals.clone();
        let begun = thread::Builder::new().name("work".into()).spawn(move || {
            let bell = voice.bell.clone();
            _ = tell.send(perform(task, journals.as_deref(), voice));
            bell.ring();
        });
        if let Err(error) = begun {
            return complain!("plumora-files: nothing can be done: {error}");
        }
        self.next += 1;
        self.all.push(Work { number: self.next, is, control, began: Instant::now(), told, replies, done });
    }

    /// Those that are over.
    pub fn take(&mut self) -> Vec<(Is, Undone)> {
        let mut over = Vec::new();
        self.all.retain(|work| match work.done.try_recv() {
            Ok(done) => {
                over.push((work.is, done));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        over
    }

    /// The window has gone. What does not need it goes on, and the rest waits for the next window.
    pub fn finish(mut self) {
        while !self.all.is_empty() && !self.all.iter().any(Work::asks) {
            // Nobody can let it go on any more.
            self.all.iter().for_each(|work| work.control.go_on());
            thread::sleep(Duration::from_millis(50));
            self.take();
        }
    }
}

/// Speaks for the window.
struct Voice {
    told: Arc<Mutex<Told>>,
    hears: Receiver<Reply>,
    bell: Bell,
    control: Control,
}

impl Voice {
    fn ask(&self, question: Question) -> Option<Reply> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).question = Some(question);
        self.bell.ring();
        loop {
            match self.hears.recv_timeout(Duration::from_millis(200)) {
                Ok(reply) => return Some(reply),
                Err(_) if self.control.is_stopped() => {
                    self.told.lock().unwrap_or_else(PoisonError::into_inner).question = None;
                    return None;
                }
                Err(RecvTimeoutError::Timeout) => {}
                // The window has gone, and the program ends in a moment. Nobody has stopped this, so its journal has to
                // stay for the next window.
                Err(RecvTimeoutError::Disconnected) => thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// For what has no journal and is no copy.
    fn count(&self, path: &Path, files: u64, all_files: u64) {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.progress = Progress { path: path.to_path_buf(), files, all_files, ..Progress::default() };
    }
}

impl Partner for Voice {
    fn conflict(&mut self, conflict: &Conflict) -> (Answer, bool) {
        match self.ask(Question::Conflict(conflict.clone())) {
            Some(Reply::Conflict(answer, for_all)) => (answer, for_all),
            _ => (Answer::Stop, true),
        }
    }

    fn trouble(&mut self, trouble: &Trouble<'_>) -> Choice {
        let (path, kind) = (trouble.path.to_path_buf(), trouble.error.kind());
        let text = trouble.error.to_string();
        match self.ask(Question::Trouble { path, kind, text, is_early: trouble.is_early }) {
            Some(Reply::Trouble(choice)) => choice,
            _ => Choice::Stop,
        }
    }

    fn tell(&mut self, progress: &Progress) {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).progress = progress.clone();
        self.bell.ring();
    }
}

fn perform(task: Task, journals: Option<&Path>, mut voice: Voice) -> Undone {
    let control = voice.control.clone();
    match task {
        Task::Deed(deed) => deed.perform(journals, &mut voice, &control),
        Task::Left(left) => Deed::resume(left, &mut voice, &control),
        Task::Erase(all) => {
            let count = all.len() as u64;
            let each = |(at, what): (usize, &Trashed)| {
                throw_away(what, &control, &mut |path| voice.count(path, at as u64, count))
            };
            removed(all.iter().enumerate().flat_map(each).collect(), &control)
        }
        Task::Remove(paths) => {
            let count = paths.len() as u64;
            let each = |(at, path): (usize, &PathBuf)| {
                plumora_deeds::remove(path, &control, &mut |gone| voice.count(gone, at as u64, count))
            };
            removed(paths.iter().enumerate().flat_map(each).collect(), &control)
        }
        Task::Pack { folder, names, kind, name } => {
            voice.count(&folder.join(&name), 0, 0);
            let done = pack((&folder, &names), (kind, &name), &Tools::find(), &control);
            made(vec![(folder.join(name), done)], &control)
        }
        Task::Make { folder, name, is_folder } => {
            let done = if is_folder { make_folder(&folder, &name) } else { make_file(&folder, &name) };
            made(vec![(folder.join(name), done.map(|name| folder.join(name)))], &control)
        }
        Task::Unpack { archives, into } => {
            let (tools, count) = (Tools::find(), archives.len() as u64);
            let mut all = Vec::new();
            for (at, archive) in archives.into_iter().enumerate() {
                if control.is_stopped() {
                    break;
                }
                voice.count(&archive, at as u64, count);
                let done = unpack(&archive, &into, &tools, &control);
                all.push((archive, done));
            }
            made(all, &control)
        }
    }
}

/// An empty one, with the first of these names that nothing has.
fn make_file(inside: &Path, name: &str) -> std::io::Result<std::ffi::OsString> {
    let mut number = 1;
    loop {
        let name = numbered(name.as_ref(), number);
        match std::fs::File::create_new(inside.join(&name)) {
            Ok(_) => return Ok(name),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

fn removed(failed: Vec<(PathBuf, std::io::Error)>, control: &Control) -> Undone {
    let failed = failed.into_iter().map(|(path, error)| Failure { path, error }).collect();
    Undone { failed, is_stopped: control.is_stopped(), ..Undone::default() }
}

fn made(all: Vec<(PathBuf, std::io::Result<PathBuf>)>, control: &Control) -> Undone {
    let mut done = Undone { is_stopped: control.is_stopped(), ..Undone::default() };
    for (path, result) in all {
        match result {
            Ok(new) => done.new.push(new),
            Err(error) if error.kind() == ErrorKind::Interrupted && done.is_stopped => {}
            Err(error) => done.failed.push(Failure { path, error }),
        }
    }
    let new = mem::take(&mut done.new);
    if !new.is_empty() {
        done.opposite = Some(Deed::Trash(new.clone()));
    }
    Undone { new, ..done }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use plumora_deeds::{Answer, Deed, Job, Kind, Undone};

    use super::{Is, Question, Reply, Task, Works};
    use crate::bell::Bell;
    use crate::testing::Disk;

    fn until<T>(mut is: impl FnMut() -> Option<T>) -> T {
        let begun = Instant::now();
        loop {
            if let Some(it) = is() {
                return it;
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn copy(disk: &Disk) -> Task {
        Task::Deed(Deed::Do(Job::into_folder(Kind::Copy, &[disk.path("a")], &disk.path("to"))))
    }

    #[test]
    fn a_question_waits_for_its_answer() {
        let disk = Disk::new("work");
        fs::create_dir(disk.path("to")).unwrap();
        fs::write(disk.path("a"), "new").unwrap();
        let mut works = Works::new(Bell::new().unwrap(), Some(disk.path("journals")));
        let over = |works: &mut Works| -> Undone { until(|| works.take().pop()).1 };
        works.begin(copy(&disk), Is::New);
        assert_eq!(over(&mut works).new, [disk.path("to/a")]);
        works.begin(copy(&disk), Is::New);
        until(|| works.all[0].asks().then_some(()));
        let is_conflict = works.all[0].question(|question| matches!(question, Question::Conflict(_)));
        assert_eq!((is_conflict, works.take().len()), (Some(true), 0));
        works.all[0].reply(Reply::Conflict(Answer::KeepBoth, false));
        let done = over(&mut works);
        assert!(done.opposite.is_some() && disk.path("to/a 2").exists() && works.all.is_empty());
        // Whoever stops it while it asks gets no answer.
        works.begin(copy(&disk), Is::New);
        until(|| works.all[0].asks().then_some(()));
        works.all[0].control.stop();
        assert!(over(&mut works).is_stopped);
    }

    #[test]
    fn a_window_that_closes_leaves_what_asks_to_the_next_one() {
        let disk = Disk::new("finish");
        fs::create_dir(disk.path("to")).unwrap();
        fs::write(disk.path("a"), "new").unwrap();
        let begin = || {
            let mut works = Works::new(Bell::new().unwrap(), Some(disk.path("journals")));
            works.begin(copy(&disk), Is::New);
            works.finish();
        };
        begin();
        assert!(disk.path("to/a").exists());
        begin();
        assert_eq!(fs::read_dir(disk.path("journals")).unwrap().count(), 1);
    }

    #[test]
    fn what_asks_is_not_stopped_because_the_window_has_gone() {
        let disk = Disk::new("gone");
        fs::create_dir(disk.path("to")).unwrap();
        for name in ["a", "to/a"] {
            fs::write(disk.path(name), name).unwrap();
        }
        let mut works = Works::new(Bell::new().unwrap(), Some(disk.path("journals")));
        works.begin(copy(&disk), Is::New);
        works.finish();
        // More than it takes to hear that nobody is there, as the program does not end at once.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(fs::read_dir(disk.path("journals")).unwrap().count(), 1);
    }
}
