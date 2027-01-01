//! Files that come onto the desktop or into a folder on it: from the shelf, from other programs, and from the clipboard.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};
use std::thread;

use alovira::Vec2;
use plumora_base::complain;
use plumora_deeds::{Answer, Choice, Conflict, Control, Job, Kind, Partner, Report, Trouble, run};
use plumora_files::are_on_one_disk;
use plumora_look::{Ask, Desktop};

use super::carry::Coming;
use super::deeds::{Deed, Failure};
use super::files::Kind as FileKind;
use super::naming::Notice;
use super::state::Icons;
use super::watch::Watch;

/// Nobody is asked: nothing is replaced, and what does not work is said at the end.
struct Quiet;

impl Partner for Quiet {
    fn conflict(&mut self, _: &Conflict) -> (Answer, bool) {
        (Answer::KeepBoth, true)
    }

    fn trouble(&mut self, _: &Trouble<'_>) -> Choice {
        Choice::SkipAll
    }
}

/// Files that come, and where they go.
pub struct Goal {
    pub kind: Kind,
    /// A folder on the desktop, or else the desktop itself.
    pub folder: Option<PathBuf>,
    /// Where the first of them is to stand.
    pub at: Option<Vec2>,
    /// Out of the clipboard.
    pub is_pasted: bool,
}

impl Icons {
    /// Copies of what was on the shelf.
    pub fn take_copies(&mut self, files: Vec<PathBuf>, at: Vec2) {
        let folder = self.folder_at(at, &[]);
        self.bring(files, Goal { kind: Kind::Copy, folder, at: Some(at), is_pasted: false });
    }

    /// Out of another program. On the same disk they move and to another one they are copied, as everywhere.
    pub fn take_brought(&mut self, files: Vec<PathBuf>, moves: bool, at: Option<Vec2>) {
        self.above = None;
        let folder = at.and_then(|at| self.folder_at(at, &[]));
        let Some(into) = folder.clone().or_else(|| self.seen.folder.clone()) else { return };
        let moves = moves && files.iter().all(|file| are_on_one_disk(file, &into));
        self.bring(files, Goal { kind: if moves { Kind::Move } else { Kind::Copy }, folder, at, is_pasted: false });
    }

    /// What comes next from the clipboard is for somebody else.
    pub fn forget_paste(&mut self) {
        self.pastes = None;
    }

    /// Whether this was for the desktop.
    pub fn take_pasted(&mut self, files: &[PathBuf], is_cut: bool) -> bool {
        let Some(at) = self.pastes.take() else { return false };
        let kind = if is_cut { Kind::Move } else { Kind::Copy };
        self.bring(files.to_vec(), Goal { kind, folder: None, at, is_pasted: true });
        true
    }

    /// The folder that stands there, unless it is one of these itself.
    pub(super) fn folder_at(&self, at: Vec2, without: &[OsString]) -> Option<PathBuf> {
        let file = self.file(self.at(at)?)?;
        (file.kind == FileKind::Folder && !without.contains(&file.name)).then(|| self.path(&file.name))?
    }

    pub(super) fn bring(&mut self, mut files: Vec<PathBuf>, goal: Goal) {
        let Some(folder) = goal.folder.clone().or_else(|| self.seen.folder.clone()) else { return };
        // A copy beside the file itself is wanted only by whoever pastes it.
        files.retain(|file| goal.is_pasted && goal.kind == Kind::Copy || file.parent() != Some(&folder));
        if files.is_empty() || self.coming.is_some() {
            return;
        }
        let (tell, comes) = channel();
        let ring = self.watch.as_ref().map(Watch::ringer);
        let kind = goal.kind;
        let copy = move || {
            let job = Job::into_folder(kind, &files, &folder);
            _ = tell.send(run(&job, None, &mut Quiet, &Control::default()));
            if let Some(ring) = ring {
                ring();
            }
        };
        let at = goal.at.filter(|_| goal.folder.is_none());
        let cell = self.grid.as_ref().zip(at).map(|(grid, at)| grid.at(at));
        match thread::Builder::new().name("copies".into()).spawn(copy) {
            Ok(_) => self.coming = Some(Coming { comes, cell, is_cut: goal.is_pasted && goal.kind == Kind::Move }),
            Err(error) => complain!("plumora-desk: nothing can be copied: {error}"),
        }
    }

    /// Once they are there.
    pub(super) fn settle(&mut self, desktop: &Desktop) {
        let Some(coming) = &self.coming else { return };
        let is_cut = coming.is_cut;
        let (report, cell) = match coming.comes.try_recv() {
            Ok(report) => (report, coming.cell),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => (Report::default(), None),
        };
        self.coming = None;
        if is_cut && self.ask.is_none() {
            self.ask = Some(Ask::EndCut);
        }
        let first = report
            .made
            .first()
            .or(report.moved.first().map(|(_, to)| to))
            .and_then(|path| path.file_name())
            .map(ToOwned::to_owned);
        let cell = cell.filter(|cell| self.is_free(*cell));
        if let (Some(name), Some(cell)) = (first, cell) {
            self.places.set(&[(name, Some(cell))]);
        }
        let back: Vec<_> = report.moved.into_iter().map(|(from, to)| (to, from)).collect();
        self.history.add((!back.is_empty()).then_some(Deed::Move(back)));
        self.history.add((!report.made.is_empty()).then_some(Deed::Trash(report.made)));
        if let Some((path, error)) = report.failed.into_iter().next() {
            let error: io::Error = error;
            let name = path.file_name().unwrap_or_default().to_os_string();
            self.notice = Some(Notice::of(&Failure { name, error }, desktop));
        }
    }
}
