//! Somebody who works on a job: asks, tells, writes down, and can be stopped between any two steps.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::data::Steps;
use crate::job::{Kind, Report};
use crate::journal::Journal;
use crate::partner::{Answer, Choice, Control, Partner, Progress, Step, Trouble};

/// Nobody can read more of it in a second.
const TOLD: Duration = Duration::from_millis(60);
/// The speed is that of about so long.
const LATELY: f64 = 2.0;

/// Somebody wants the whole to end.
#[derive(Debug)]
pub(crate) struct Stopped;

pub(crate) struct Worker<'a> {
    pub(crate) partner: &'a mut dyn Partner,
    pub(crate) control: &'a Control,
    pub(crate) journal: Option<Journal>,
    /// Of the files that are only half there.
    pub(crate) id: u64,
    pub(crate) kind: Kind,
    pub(crate) report: Report,
    pub(crate) for_all: Option<Answer>,
    /// Folders that were made in others that were there before, as far as the journal knows.
    pub(crate) made: HashSet<PathBuf>,
    skips_all: bool,
    /// Files with several names, and what the first of them is called in the copy.
    pub(crate) names: HashMap<(u64, u64), (PathBuf, OsString)>,
    pub(crate) progress: Progress,
    told: Option<Instant>,
    measured: (Instant, u64),
}

impl<'a> Worker<'a> {
    pub(crate) fn new(partner: &'a mut dyn Partner, control: &'a Control, kind: Kind, id: u64) -> Self {
        Self {
            partner,
            control,
            journal: None,
            id,
            kind,
            report: Report::default(),
            for_all: None,
            made: HashSet::new(),
            skips_all: false,
            names: HashMap::new(),
            progress: Progress::default(),
            told: None,
            measured: (Instant::now(), 0),
        }
    }

    /// Waits while it is held. An error if somebody stops it, or if a test wants one.
    pub(crate) fn before(&mut self, step: Step, path: &Path) -> io::Result<()> {
        if self.control.is_paused() {
            self.tell(true);
        }
        if !self.control.passes() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.partner.before(step, path)
    }

    /// Does it, and asks what to do when it goes wrong. Nothing if it is left out.
    pub(crate) fn tries<T>(
        &mut self,
        path: &Path,
        mut does: impl FnMut(&mut Self) -> io::Result<T>,
    ) -> Result<Option<T>, Stopped> {
        loop {
            let error = match does(self) {
                Ok(done) => return Ok(Some(done)),
                Err(_) if self.control.is_stopped() => return Err(Stopped),
                Err(error) => error,
            };
            let choice = if self.skips_all {
                Choice::Skip
            } else {
                self.partner.trouble(&Trouble { path, error: &error, is_early: false })
            };
            match choice {
                Choice::Again => continue,
                Choice::Stop => {
                    self.report.failed.push((path.to_path_buf(), error));
                    self.control.stop();
                    return Err(Stopped);
                }
                Choice::SkipAll => self.skips_all = true,
                Choice::Skip => {}
            }
            self.report.failed.push((path.to_path_buf(), error));
            return Ok(None);
        }
    }

    /// Writes it down. Without a journal it goes on, only that nobody can go on after an interruption.
    pub(crate) fn note(&mut self, line: &str) -> Result<(), Stopped> {
        if self.journal.is_none() {
            return Ok(());
        }
        let noted = self.before(Step::Note, Path::new(line));
        if self.control.is_stopped() {
            return Err(Stopped);
        }
        if let Some(journal) = &mut self.journal
            && noted.and_then(|()| journal.note(line)).is_err()
            && let Some(journal) = self.journal.take()
        {
            // Half of one would say something wrong.
            journal.end();
        }
        Ok(())
    }

    pub(crate) fn begin_file(&mut self, path: PathBuf) {
        self.progress.path = path;
        self.tell(false);
    }

    /// `bytes` of one file, all at once.
    pub(crate) fn file_done(&mut self, before: u64, bytes: u64) {
        self.progress.bytes = before + bytes;
        self.progress.files += 1;
        self.measure();
        self.tell(false);
    }

    fn measure(&mut self) {
        let (since, bytes) = self.measured;
        let seconds = since.elapsed().as_secs_f64();
        if seconds < 0.25 {
            return;
        }
        let now = self.progress.bytes.saturating_sub(bytes) as f64 / seconds;
        let part = if self.progress.speed > 0.0 { (seconds / LATELY).min(1.0) } else { 1.0 };
        self.progress.speed += (now - self.progress.speed) * part;
        self.measured = (Instant::now(), self.progress.bytes);
    }

    pub(crate) fn tell(&mut self, at_once: bool) {
        if at_once || self.told.is_none_or(|told| told.elapsed() >= TOLD) {
            self.partner.tell(&self.progress);
            self.told = Some(Instant::now());
        }
    }
}

/// The steps within one file.
pub(crate) struct Within<'w, 'a> {
    pub(crate) worker: &'w mut Worker<'a>,
    pub(crate) path: &'w Path,
}

impl Steps for Within<'_, '_> {
    fn before(&mut self, step: Step) -> io::Result<()> {
        let was_paused = self.worker.control.is_paused();
        let done = self.worker.before(step, self.path);
        if was_paused {
            self.worker.measured = (Instant::now(), self.worker.progress.bytes);
        }
        let checks = step == Step::Check;
        if self.worker.progress.checks != checks {
            self.worker.progress.checks = checks;
        }
        self.worker.tell(false);
        done
    }

    fn done(&mut self, bytes: u64) {
        self.worker.progress.bytes += bytes;
        self.worker.measure();
        self.worker.tell(false);
    }
}
