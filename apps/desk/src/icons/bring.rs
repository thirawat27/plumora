//! Files from the shelf that somebody lets go on the desktop. Copies of them come into its folder.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{TryRecvError, channel};
use std::thread;

use alovira::Vec2;
use plumora_base::complain;
use plumora_deeds::{Answer, Choice, Conflict, Control, Job, Kind, Partner, Report, Trouble, run};
use plumora_look::Desktop;

use super::carry::Coming;
use super::deeds::{Deed, Failure};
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

impl Icons {
    pub fn bring(&mut self, mut files: Vec<PathBuf>, at: Vec2) {
        let Some(folder) = self.seen.folder.clone() else { return };
        files.retain(|file| file.parent() != Some(&folder));
        if files.is_empty() || self.coming.is_some() {
            return;
        }
        let (tell, comes) = channel();
        let ring = self.watch.as_ref().map(Watch::ringer);
        let copy = move || {
            let job = Job::into_folder(Kind::Copy, &files, &folder);
            _ = tell.send(run(&job, None, &mut Quiet, &Control::default()));
            if let Some(ring) = ring {
                ring();
            }
        };
        match thread::Builder::new().name("copies".into()).spawn(copy) {
            Ok(_) => self.coming = Some(Coming { comes, cell: self.grid.map(|grid| grid.at(at)) }),
            Err(error) => complain!("plumora-desk: nothing can be copied: {error}"),
        }
    }

    /// Once they are there.
    pub(super) fn settle(&mut self, desktop: &Desktop) {
        let Some(coming) = &self.coming else { return };
        let (report, cell) = match coming.comes.try_recv() {
            Ok(report) => (report, coming.cell),
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => (Report::default(), None),
        };
        self.coming = None;
        let first = report.made.first().and_then(|path| path.file_name()).map(ToOwned::to_owned);
        let cell = cell.filter(|cell| self.spots.iter().all(|spot| spot.cell != *cell));
        if let (Some(name), Some(cell)) = (first, cell) {
            self.places.set(&[(name, Some(cell))]);
        }
        self.history.add((!report.made.is_empty()).then_some(Deed::Trash(report.made)));
        if let Some((path, error)) = report.failed.into_iter().next() {
            let error: io::Error = error;
            let name = path.file_name().unwrap_or_default().to_os_string();
            self.notice = Some(Notice::of(&Failure { name, error }, desktop));
        }
    }
}
