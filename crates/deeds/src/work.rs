//! Copies and moves. A move on the same disk is another name. To another disk it is a copy that was read back, and only then
//! the original goes.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use plumora_base::escaped;
use plumora_files::numbered;
use rustix::fs::{Mode, Stat, mkdirat};
use rustix::io::Errno;
use rustix::process::geteuid;

use crate::attributes::dress;
use crate::job::{Item, Job, Kind, Report};
use crate::journal::{Begun, Journal, Left};
use crate::one::{Goal, rename};
use crate::partner::{Answer, Choice, Conflict, Control, Partner, Step, Trouble};
use crate::place::{Folder, Stamp, is_alike, is_folder, is_same, key, size_of, there};
use crate::take::{Copied, take};
use crate::walk::{is_within, sum};
use crate::worker::{Stopped, Worker};

/// Deeper folders are not copied. Everything below the first has to be held open at the same time.
const DEEPEST: usize = 800;
/// On these disks a copy needs no room of its own as long as it is the same: btrfs, XFS, ZFS and bcachefs.
const SHARING: [u32; 4] = [0x9123_683E, 0x5846_5342, 0x2FC1_2FC1, 0xCA45_1A4E];
/// More files of the same name are not looked for.
const MOST: u32 = 100_000;

/// Does it, and returns when it is done or stopped. Only with a journal can it go on after an interruption.
pub fn run(job: &Job, journal: Option<Journal>, partner: &mut dyn Partner, control: &Control) -> Report {
    work(job, &[], Before { journal, ..Before::default() }, partner, control)
}

/// Goes on with a job that was interrupted.
pub fn resume(left: Left, partner: &mut dyn Partner, control: &Control) -> Report {
    let before = Before { journal: Some(left.journal), for_all: left.for_all, made: left.made };
    work(&left.job, &left.begun, before, partner, control)
}

/// What is known before it begins.
#[derive(Default)]
struct Before {
    journal: Option<Journal>,
    for_all: Option<Answer>,
    made: HashSet<PathBuf>,
}

fn work(job: &Job, begun: &[Option<Begun>], before: Before, partner: &mut dyn Partner, control: &Control) -> Report {
    let id = before.journal.as_ref().map_or_else(|| u64::from(std::process::id()) << 32, Journal::id);
    let mut worker = Worker::new(partner, control, job.kind, id);
    (worker.journal, worker.for_all, worker.made) = (before.journal, before.for_all, before.made);
    if worker.count(job).is_err() {
        worker.report.is_stopped = true;
        worker.end();
        return worker.report;
    }
    for (number, item) in job.items.iter().enumerate() {
        let begun = begun.get(number).and_then(Option::as_ref);
        if begun.is_some_and(|begun| begun.is_done) {
            continue;
        }
        // The names of the last one are no help, but they would need room.
        worker.names.clear();
        if worker.item(number, item, begun).is_err() {
            break;
        }
    }
    worker.report.is_stopped = control.is_stopped();
    worker.end();
    worker.report
}

/// Where something is in the tree that is copied.
#[derive(Clone, Copy)]
struct At<'b> {
    depth: usize,
    /// What is above it was there before. Otherwise only the one above counts as new.
    is_top: bool,
    /// This was interrupted, and so a part of it can be there.
    again: bool,
    /// Then everything that is there is a copy of this.
    is_ours: bool,
    /// What was decided before that.
    begun: Option<&'b Begun>,
    /// Of an item at the top.
    number: Option<usize>,
}

/// What to do with something whose name may be there already.
enum Way {
    To(Goal),
    /// Both are folders, and what is in them comes together.
    Join(OsString),
    /// It is there already, under this name.
    Done(OsString),
    Skip,
}

impl Worker<'_> {
    fn end(&mut self) {
        if let Some(journal) = self.journal.take() {
            journal.end();
        }
        self.tell(true);
    }

    /// How much there is to copy, and whether there is room for it. What only gets another name is done at once.
    fn count(&mut self, job: &Job) -> Result<(), Stopped> {
        let disk = |path: &Path| rustix::fs::lstat(path).ok().map(|is| is.st_dev);
        let stays = |item: &&Item| job.kind == Kind::Move && disk(&item.from) == disk(&item.into.join("."));
        let (near, far): (Vec<&Item>, Vec<&Item>) = job.items.iter().partition(stays);
        let sum = sum(&far.iter().map(|item| item.from.clone()).collect::<Vec<_>>(), self.control);
        self.progress.all_bytes = sum.bytes;
        self.progress.all_files = sum.files + near.len() as u64;
        self.tell(true);
        let Some(first) = far.first().filter(|first| far.iter().all(|item| item.into == first.into)) else {
            return Ok(());
        };
        let can_share = |path: &Path| rustix::fs::statfs(path).is_ok_and(|is| SHARING.contains(&(is.f_type as u32)));
        if can_share(&first.into) && disk(&first.from) == disk(&first.into.join(".")) {
            return Ok(());
        }
        loop {
            let Ok(is) = rustix::fs::statvfs(&first.into) else { return Ok(()) };
            if is.f_blocks == 0 || is.f_bavail.saturating_mul(is.f_frsize) >= sum.room {
                return Ok(());
            }
            let error = ErrorKind::StorageFull.into();
            match self.partner.trouble(&Trouble { path: &first.into, error: &error, is_early: true }) {
                Choice::Again => {}
                Choice::Skip | Choice::SkipAll => return Ok(()),
                Choice::Stop => {
                    self.control.stop();
                    return Err(Stopped);
                }
            }
        }
    }

    fn item(&mut self, number: usize, item: &Item, begun: Option<&Begun>) -> Result<(), Stopped> {
        let folder = item.from.parent().filter(|it| !it.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let Some(name) = item.from.file_name() else {
            return self.tries(&item.from, |_| Err::<(), _>(ErrorKind::InvalidInput.into())).map(|_| ());
        };
        let Some((from, to)) = self.tries(&item.from, |_| Ok((Folder::open(folder)?, Folder::open(&item.into)?)))?
        else {
            return Ok(());
        };
        let failed = self.report.failed.len();
        let is_ours = begun.is_some_and(|begun| !begun.joins && !begun.replaces);
        let at = At { depth: 0, is_top: true, again: begun.is_some(), is_ours, begun, number: Some(number) };
        let copied = self.bring((&from, name), (&to, &item.name), at)?;
        if let Some(copied) = copied {
            self.finish(number, &from, &copied, &to)?;
        }
        if self.report.failed.len() == failed {
            self.note(&format!("done {number}"))?;
        }
        Ok(())
    }

    /// All of it is copied. The names go to the disk as well, and then the original of a move goes.
    fn finish(&mut self, number: usize, from: &Folder, copied: &Copied, to: &Folder) -> Result<(), Stopped> {
        let synced = self.tries(&to.path.clone(), |worker| {
            worker.before(Step::SyncFolder, &to.path)?;
            to.sync()
        })?;
        if synced.is_none() || self.kind == Kind::Copy {
            return Ok(());
        }
        self.note(&format!("there {number}"))?;
        let mut failed = Vec::new();
        take(from, copied, &mut |path| self.before(Step::Take, path), &mut failed);
        if self.control.is_stopped() {
            return Err(Stopped);
        }
        self.report.failed.extend(failed);
        Ok(())
    }

    /// Brings something to its goal, with everything in it. Returns what was copied and still has to go.
    fn bring(
        &mut self,
        (from, name): (&Folder, &OsStr),
        (to, wanted): (&Folder, &OsStr),
        at: At<'_>,
    ) -> Result<Option<Copied>, Stopped> {
        let path = from.path.join(name);
        loop {
            let is = match from.find(name) {
                // It was moved before the interruption.
                Ok(None) if at.again && self.kind == Kind::Move => {
                    if let Some(begun) = at.begun.filter(|begun| matches!(to.find(&begun.name), Ok(Some(_)))) {
                        self.tell_new(&path, to.path.join(&begun.name), at);
                    }
                    return Ok(None);
                }
                found => found.and_then(|found| found.ok_or_else(|| ErrorKind::NotFound.into())),
            };
            let mut known = Some(is);
            let Some(is) = self.tries(&path, |_| known.take().unwrap_or_else(|| from.stat(name)))? else {
                return Ok(None);
            };
            let mut way = None;
            while way.is_none() {
                way = match self.way((from, name), &is, (to, wanted), at) {
                    Ok(way) => Some(way?),
                    Err(error) => {
                        let mut error = Some(error);
                        let again = self.tries(&path, |_| error.take().map_or(Ok(()), Err))?;
                        if again.is_none() {
                            return Ok(None);
                        }
                        None
                    }
                };
            }
            let goal = match way.unwrap_or(Way::Skip) {
                Way::Skip => {
                    self.report.skipped.push(path);
                    self.progress.files += 1;
                    return Ok(None);
                }
                Way::Done(wanted) => {
                    if at.is_ours {
                        self.tell_new(&path, to.path.join(wanted), at);
                    }
                    let before = self.progress.bytes;
                    self.file_done(before, size_of(&is));
                    return Ok(Some(Copied { name: name.into(), stamp: Stamp::of(&is), inside: None }));
                }
                Way::Join(name) => (Goal { name, replaces: false, number: None }, true),
                Way::To(goal) => (Goal { number: at.number, ..goal }, false),
            };
            let (goal, joins) = goal;
            let is_noted = at.begun.is_some_and(|begun| begun.name == goal.name);
            if let Some(number) = at.number.filter(|_| !is_noted) {
                let how = if joins {
                    "join"
                } else if goal.replaces {
                    "replace"
                } else {
                    "new"
                };
                self.note(&format!("begin {number} {how} {}", escaped(&goal.name)))?;
            }
            match self.carry((from, name), &is, (to, &goal, joins), at)? {
                Some(done) => return Ok(done),
                // Something else has the name by now.
                None => continue,
            }
        }
    }

    /// Nothing if the name was taken in the meantime.
    #[allow(clippy::type_complexity)]
    fn carry(
        &mut self,
        (from, name): (&Folder, &OsStr),
        is: &Stat,
        (to, goal, joins): (&Folder, &Goal, bool),
        at: At<'_>,
    ) -> Result<Option<Option<Copied>>, Stopped> {
        let path = from.path.join(name);
        let taken = |error: &io::Error| error.kind() == ErrorKind::AlreadyExists;
        if self.kind == Kind::Move && !joins {
            let mut is_taken = false;
            let moved = self.tries(&path, |worker| match worker.rename((from, name), is, (to, goal)) {
                Err(error) if taken(&error) => {
                    is_taken = true;
                    Ok(true)
                }
                other => other,
            })?;
            match moved {
                _ if is_taken => return Ok(None),
                None => return Ok(Some(None)),
                Some(true) => {
                    self.report.moved.push((path, to.path.join(&goal.name)));
                    self.progress.files += 1;
                    self.tell(false);
                    return Ok(Some(None));
                }
                // Another disk.
                Some(false) => {}
            }
        }
        if is_folder(is) {
            return self.folder((from, name), is, (to, goal, joins), at);
        }
        self.begin_file(path.clone());
        let before = self.progress.bytes;
        let mut is_taken = false;
        let copied = self.tries(&path, |worker| match worker.copy_one((from, name), is, (to, goal)) {
            Err(error) if taken(&error) => {
                is_taken = true;
                Ok(None)
            }
            other => other.map(Some),
        })?;
        if is_taken {
            self.progress.bytes = before;
            return Ok(None);
        }
        self.file_done(before, size_of(is));
        let Some(Some(stamp)) = copied else { return Ok(Some(None)) };
        if is.st_nlink > 1 {
            self.names.entry(key(is)).or_insert_with(|| (to.path.clone(), goal.name.clone()));
        }
        self.tell_new(&path, to.path.join(&goal.name), at);
        Ok(Some(Some(Copied { name: name.into(), stamp, inside: None })))
    }

    fn tell_new(&mut self, from: &Path, to: PathBuf, at: At<'_>) {
        if at.is_top {
            match self.kind {
                Kind::Copy => self.report.made.push(to),
                Kind::Move => self.report.moved.push((from.to_path_buf(), to)),
            }
        }
    }

    /// Says whether that was possible. Another disk needs a copy.
    fn rename(&mut self, (from, name): (&Folder, &OsStr), is: &Stat, (to, goal): (&Folder, &Goal)) -> io::Result<bool> {
        if is.st_dev != to.own()?.st_dev {
            return Ok(false);
        }
        self.make_way(to, goal)?;
        let done = self.before(Step::Rename, &from.path.join(name));
        match done.and_then(|()| rename((from, name), (to, &goal.name))) {
            Ok(()) => Ok(true),
            Err(error) if error.raw_os_error() == Some(Errno::XDEV.raw_os_error()) => Ok(false),
            Err(error) => Err(error),
        }
    }

    #[allow(clippy::type_complexity)]
    fn folder(
        &mut self,
        (from, name): (&Folder, &OsStr),
        is: &Stat,
        (to, goal, joins): (&Folder, &Goal, bool),
        at: At<'_>,
    ) -> Result<Option<Option<Copied>>, Stopped> {
        let path = from.path.join(name);
        let goal_path = to.path.join(&goal.name);
        let at = At { is_ours: at.is_ours || joins && self.made.contains(&goal_path), ..at };
        let mut is_taken = false;
        let opened = self.tries(&path, |worker| {
            if at.depth >= DEEPEST {
                return Err(io::Error::other("there are too many folders in each other"));
            }
            let own = from.enter(name)?;
            let names = own.names()?;
            if !joins {
                worker.make_way(to, goal)?;
                if at.is_top && at.depth > 0 {
                    // What was there before looks the same after an interruption, but keeps its own rights.
                    let line = format!("folder {}", escaped(goal_path.as_os_str()));
                    worker.note(&line).map_err(|_| ErrorKind::Interrupted)?;
                }
                worker.before(Step::Folder, &goal_path)?;
                // Nobody else looks into it before it has its own rights.
                match mkdirat(&to.fd, &goal.name, Mode::RWXU) {
                    Err(Errno::EXIST) => {
                        is_taken = true;
                        return Ok(None);
                    }
                    made => made?,
                }
            }
            Ok(Some((own, names, to.enter(&goal.name)?)))
        })?;
        if is_taken {
            return Ok(None);
        }
        let Some(Some((own, names, new))) = opened else { return Ok(Some(None)) };
        if !joins || at.is_ours {
            self.tell_new(&path, new.path.clone(), at);
        }
        if joins && at.is_ours {
            // It may have the rights of the original already, and nobody may write into it.
            let is = new.own().ok().filter(|is| is.st_uid == geteuid().as_raw() && is.st_mode & 0o700 != 0o700);
            _ = is.map(|is| rustix::fs::fchmod(&new.fd, Mode::from_raw_mode(is.st_mode & 0o7777) | Mode::RWXU));
        }
        let mut inside = Vec::new();
        for name in &names {
            let at = At {
                depth: at.depth + 1,
                is_top: at.is_top && joins && !at.is_ours,
                again: at.again,
                is_ours: at.is_ours,
                begun: None,
                number: None,
            };
            inside.extend(self.bring((&own, name), (&new, name), at)?);
        }
        let is_there = at.begun.is_some_and(|begun| begun.is_there);
        let synced = self.tries(&new.path.clone(), |worker| {
            // One that was there before keeps its own rights.
            if (!joins || at.is_ours) && !is_there {
                worker.before(Step::Dress, &new.path)?;
                dress(&own.fd, &new.fd, is, worker.kind == Kind::Move);
            }
            worker.before(Step::SyncFolder, &new.path)?;
            new.sync()
        })?;
        // What may not have come to the disk keeps its original.
        let copied = synced.map(|()| Copied { name: name.into(), stamp: Stamp::of(is), inside: Some(inside) });
        Ok(Some(copied))
    }

    /// Looks what has the name already, and asks if something does.
    fn way(
        &mut self,
        (from, name): (&Folder, &OsStr),
        is: &Stat,
        (to, wanted): (&Folder, &OsStr),
        at: At<'_>,
    ) -> io::Result<Result<Way, Stopped>> {
        let wanted = at.begun.map_or(wanted, |begun| &begun.name);
        if is_folder(is) && at.depth == 0 && is_within(to, is)? {
            return Err(io::Error::new(ErrorKind::InvalidInput, "a folder cannot go into itself"));
        }
        let free = |name: OsString| Ok(Ok(Way::To(Goal { name, replaces: false, number: None })));
        let Some(old) = to.find(wanted)? else { return free(wanted.to_os_string()) };
        let is_here = is_same(&from.own()?, &to.own()?);
        if is_here && name == wanted {
            // A copy beside the original, or nothing to move.
            return if self.kind == Kind::Copy { free(another(to, wanted)?) } else { Ok(Ok(Way::Skip)) };
        }
        if at.again && !at.begun.is_some_and(|begun| begun.replaces) {
            if is_folder(is) && is_folder(&old) {
                return Ok(Ok(Way::Join(wanted.to_os_string())));
            }
            if is_alike(is, &old) && self.is_the_copy((from, name), (to, wanted))? {
                return Ok(Ok(Way::Done(wanted.to_os_string())));
            }
        }
        let conflict = Conflict { new: there(from.path.join(name), is), old: there(to.path.join(wanted), &old) };
        let answer = match at.begun.filter(|begun| begun.replaces).map(|_| Answer::Replace).or(self.for_all) {
            Some(answer) => answer,
            None => {
                let (answer, for_all) = self.partner.conflict(&conflict);
                if for_all && answer != Answer::Stop {
                    self.for_all = Some(answer);
                    let word = match answer {
                        Answer::Replace => "all replace",
                        Answer::KeepBoth => "all both",
                        _ => "all skip",
                    };
                    if self.note(word).is_err() {
                        return Ok(Err(Stopped));
                    }
                }
                answer
            }
        };
        Ok(match answer {
            Answer::Stop => {
                self.control.stop();
                Err(Stopped)
            }
            Answer::Skip => Ok(Way::Skip),
            Answer::KeepBoth => return free(another(to, wanted)?),
            Answer::Replace if conflict.joins() => Ok(Way::Join(wanted.to_os_string())),
            Answer::Replace if is_folder(&old) && is_within(from, &old)? => {
                return Err(io::Error::new(ErrorKind::InvalidInput, "it lies in the folder that it would replace"));
            }
            Answer::Replace => Ok(Way::To(Goal { name: wanted.to_os_string(), replaces: true, number: None })),
        })
    }

    /// Something of the same size and time is there after an interruption. If the original is to go, each byte counts.
    fn is_the_copy(&mut self, from: (&Folder, &OsStr), to: (&Folder, &OsStr)) -> io::Result<bool> {
        if self.kind == Kind::Copy { Ok(true) } else { self.compare(from, to) }
    }
}

/// A name that is free now.
fn another(to: &Folder, name: &OsStr) -> io::Result<OsString> {
    for number in 2..MOST {
        let name = numbered(name, number);
        if to.find(&name)?.is_none() {
            return Ok(name);
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}
