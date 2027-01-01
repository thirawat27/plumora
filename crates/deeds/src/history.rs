//! What was done, and how it is taken back. Doing something says what its opposite is, so taking back is doing as well, and
//! can be taken back itself.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use plumora_files::{Trashed, restore, trash};

use crate::job::{Job, Kind, Report};
use crate::journal::{Journal, Left};
use crate::names::give;
use crate::partner::{Control, Partner};
use crate::work::{resume, run};

/// More is not remembered.
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Do(Job),
    /// Of files in this folder.
    Names {
        folder: PathBuf,
        all: Vec<(OsString, OsString)>,
    },
    Trash(Vec<PathBuf>),
    Restore(Vec<Trashed>),
    /// One after the other.
    All(Vec<Deed>),
}

#[derive(Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub error: io::Error,
}

/// What has become of a deed.
#[derive(Debug, Default)]
pub struct Undone {
    /// With this it is taken back.
    pub opposite: Option<Deed>,
    /// What could not be done. It can be tried again.
    pub rest: Option<Deed>,
    pub failed: Vec<Failure>,
    /// What is new, or has another place now.
    pub new: Vec<PathBuf>,
    pub skipped: usize,
    pub restless: usize,
    pub is_stopped: bool,
}

/// Where it is done, and by whom.
pub(crate) struct Hands<'a> {
    pub(crate) journals: Option<&'a Path>,
    pub(crate) partner: &'a mut dyn Partner,
    pub(crate) control: &'a Control,
}

impl Deed {
    /// Does it. It can take long.
    pub fn perform(self, journals: Option<&Path>, partner: &mut dyn Partner, control: &Control) -> Undone {
        perform(self, &mut Hands { journals, partner, control })
    }

    /// The same with one that was interrupted.
    pub fn resume(left: Left, partner: &mut dyn Partner, control: &Control) -> Undone {
        of_report(resume(left, partner, control))
    }

    /// The opposite of making something new.
    pub fn unmake(made: PathBuf) -> Self {
        Self::Trash(vec![made])
    }
}

fn perform(deed: Deed, hands: &mut Hands<'_>) -> Undone {
    match deed {
        Deed::Do(job) => {
            // Taking a move back needs the folders from which something came.
            if job.kind == Kind::Move {
                job.items.iter().for_each(|item| _ = fs::create_dir_all(&item.into));
            }
            let journal = hands.journals.and_then(|folder| Journal::begin(folder, &job).ok());
            of_report(run(&job, journal, hands.partner, hands.control))
        }
        Deed::Names { folder, all } => {
            let (done, failed) = give(&folder, &all);
            let new = done.iter().map(|(_, to)| folder.join(to)).collect();
            let rest: Vec<_> =
                all.into_iter().filter(|(from, to)| from != to && !done.iter().any(|it| it.0 == *from)).collect();
            let back = done.into_iter().map(|(from, to)| (to, from)).collect();
            Undone {
                opposite: some(back).map(|all| Deed::Names { folder: folder.clone(), all }),
                failed: failed.map(|(name, error)| Failure { path: folder.join(name), error }).into_iter().collect(),
                rest: some(rest).map(|all| Deed::Names { folder, all }),
                new,
                ..Undone::default()
            }
        }
        Deed::Trash(paths) => {
            let (done, rest, failed) = each(paths, hands.control, |path| trash(path), |path| path.clone());
            let (opposite, rest) = (some(done).map(Deed::Restore), some(rest).map(Deed::Trash));
            Undone { opposite, rest, failed, is_stopped: hands.control.is_stopped(), ..Undone::default() }
        }
        Deed::Restore(all) => {
            let one = |what: &Trashed| {
                _ = what.from.parent().map(fs::create_dir_all);
                restore(what).map(|()| what.from.clone())
            };
            let (done, rest, failed) = each(all, hands.control, one, |what| what.from.clone());
            let is_stopped = hands.control.is_stopped();
            let rest = some(rest).map(Deed::Restore);
            Undone {
                opposite: some(done.clone()).map(Deed::Trash),
                rest,
                failed,
                new: done,
                is_stopped,
                ..Undone::default()
            }
        }
        Deed::All(deeds) => {
            let mut whole = Undone::default();
            let (mut opposites, mut rest) = (Vec::new(), Vec::new());
            for deed in deeds {
                // The next one may need what this one has not done.
                if !whole.failed.is_empty() || whole.is_stopped {
                    rest.push(deed);
                    continue;
                }
                let done = perform(deed, hands);
                opposites.extend(done.opposite);
                rest.extend(done.rest);
                whole.failed.extend(done.failed);
                whole.new.extend(done.new);
                whole.skipped += done.skipped;
                whole.restless += done.restless;
                whole.is_stopped |= done.is_stopped;
            }
            opposites.reverse();
            (whole.opposite, whole.rest) = (joined(opposites), joined(rest));
            whole
        }
    }
}

fn of_report(report: Report) -> Undone {
    let mut back = Vec::new();
    let mut new = report.made.clone();
    new.extend(report.moved.iter().map(|(_, to)| to.clone()));
    back.extend(some(report.made).map(Deed::Trash));
    let moved: Vec<_> = report.moved.into_iter().rev().map(|(from, to)| (to, from)).collect();
    back.extend(some(moved).map(|all| Deed::Do(Job::to_places(Kind::Move, &all))));
    back.extend(some(report.replaced).map(Deed::Restore));
    Undone {
        opposite: joined(back),
        rest: None,
        failed: report.failed.into_iter().map(|(path, error)| Failure { path, error }).collect(),
        new,
        skipped: report.skipped.len(),
        restless: report.restless.len(),
        is_stopped: report.is_stopped,
    }
}

fn joined(mut all: Vec<Deed>) -> Option<Deed> {
    if all.len() < 2 { all.pop() } else { Some(Deed::All(all)) }
}

fn some<T>(all: Vec<T>) -> Option<Vec<T>> {
    (!all.is_empty()).then_some(all)
}

/// Does all that can be done, and says what is left and why.
fn each<T, U>(
    all: Vec<T>,
    control: &Control,
    one: impl Fn(&T) -> io::Result<U>,
    path: impl Fn(&T) -> PathBuf,
) -> (Vec<U>, Vec<T>, Vec<Failure>) {
    let (mut done, mut rest, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for what in all {
        if !control.passes() {
            rest.push(what);
            continue;
        }
        match one(&what) {
            Ok(it) => done.push(it),
            Err(error) => {
                failed.push(Failure { path: path(&what), error });
                rest.push(what);
            }
        }
    }
    (done, rest, failed)
}

/// What can be taken back, and done again after that.
#[derive(Debug, Default)]
pub struct History {
    back: Vec<Deed>,
    forth: Vec<Deed>,
}

impl History {
    /// Something was done, and this is its opposite.
    pub fn add(&mut self, opposite: Option<Deed>) {
        if let Some(opposite) = opposite {
            self.forth.clear();
            self.back.push(opposite);
            if self.back.len() > MOST {
                self.back.remove(0);
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.forth.is_empty()
    }

    /// The deed that takes the last one back. [`undone`](Self::undone) has to hear what became of it.
    pub fn undo(&mut self) -> Option<Deed> {
        self.back.pop()
    }

    pub fn redo(&mut self) -> Option<Deed> {
        self.forth.pop()
    }

    /// What is left can be tried again, when somebody has taken away what is in its way.
    pub fn undone(&mut self, is_undo: bool, done: &mut Undone) {
        let (from, to) = if is_undo { (&mut self.back, &mut self.forth) } else { (&mut self.forth, &mut self.back) };
        to.extend(done.opposite.take());
        from.extend(done.rest.take());
    }
}
