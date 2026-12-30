//! Copies, moves and removes files, so that none is ever lost: what is new gets its name only once it is
//! complete, nothing is written over, a link is never followed, and what goes away goes into the trash.

use crate::files::copy::Copier;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;
use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{Error, ErrorKind, Read, Result};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::SystemTime;

mod copy;
mod remove;
mod trash;

pub use remove::remove;
pub use trash::{has_trash, trash_folder};

/// No file system has longer names.
const LONGEST: usize = 255;

/// What a job counts for a file beside what is in it: many small ones take their time too.
const ENTRY: u64 = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    Copy,
    Move,
}

/// What happens where a name is taken already.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Clash {
    /// The new one gets a number.
    #[default]
    Both,
    /// The old one goes into the trash.
    Replace,
    Skip,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub way: Way,
    pub sources: Vec<PathBuf>,
    pub folder: PathBuf,
    pub clash: Clash,
    /// For the trash, see `trash::put`.
    pub date: String,
}

/// How far a job is. Whoever shows that can also stop it.
#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    all: AtomicU64,
    is_stopped: AtomicBool,
}

impl Progress {
    pub fn stop(&self) {
        self.is_stopped.store(true, Relaxed);
    }

    /// In percent.
    pub fn share(&self) -> u8 {
        let (done, all) = (self.done.load(Relaxed), self.all.load(Relaxed));
        // What grows meanwhile is not more than everything.
        (done.saturating_mul(100) / all.max(1)).min(100) as u8
    }

    fn go_on(&self, bytes: u64) -> Result<()> {
        self.done.fetch_add(bytes, Relaxed);
        if self.is_stopped.load(Relaxed) { Err(ErrorKind::Interrupted.into()) } else { Ok(()) }
    }
}

/// What was done, so that it can be undone.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Moved {
        from: PathBuf,
        to: PathBuf,
    },
    /// With the file that tells where it was.
    Trashed {
        from: PathBuf,
        to: PathBuf,
        note: PathBuf,
    },
    Made(PathBuf),
}

#[derive(Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub error: Error,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub steps: Vec<Step>,
    pub failures: Vec<Failure>,
    pub is_stopped: bool,
}

impl Outcome {
    /// Takes over how one piece ended. Whether the next one has a chance.
    fn add(&mut self, path: &Path, result: Result<()>) -> bool {
        let Err(error) = result else { return true };
        if error.kind() == ErrorKind::Interrupted {
            self.is_stopped = true;
            return false;
        }
        let is_full = matches!(error.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded);
        self.failures.push(Failure { path: path.to_path_buf(), error });
        !is_full
    }
}

// ---- Names

/// Whether a file can be called so.
pub fn is_name(name: &OsStr) -> bool {
    let bytes = name.as_bytes();
    let is_special = matches!(bytes, b"" | b"." | b"..");
    !is_special && bytes.len() <= LONGEST && !bytes.contains(&b'/') && !bytes.contains(&0)
}

/// Where the end of a name begins, such as `.txt` or `.tar.gz`. A folder has none, and neither has `.bashrc`.
pub fn end_of(name: &[u8], is_folder: bool) -> usize {
    let dot = |name: &[u8]| name.iter().rposition(|byte| *byte == b'.').filter(|at| *at > 0);
    let Some(last) = dot(name).filter(|_| !is_folder) else { return name.len() };
    // What comes after a dot in the middle of a sentence is no such end.
    if name.len() - last > 12 || name[last..].contains(&b' ') {
        return name.len();
    }
    dot(&name[..last]).filter(|at| name[*at..last] == *b".tar").unwrap_or(last)
}

/// `a.txt` becomes `a (2).txt`, and that `a (3).txt`.
fn next_name(name: &OsStr, is_folder: bool) -> OsString {
    let name = name.as_bytes();
    let (begin, end) = name.split_at(end_of(name, is_folder));
    let numbered = || {
        let open = begin.strip_suffix(b")")?;
        let at = open.iter().rposition(|byte| *byte == b'(').filter(|at| *at > 1 && open[at - 1] == b' ')?;
        let number: u32 = std::str::from_utf8(&open[at + 1..]).ok()?.parse().ok()?;
        Some((&begin[..at - 1], number.checked_add(1).filter(|next| *next > 2)?))
    };
    let (begin, number) = numbered().unwrap_or((begin, 2));
    let tail = [format!(" ({number})").as_bytes(), end].concat();
    let begin = cut(begin, LONGEST.saturating_sub(tail.len()));
    OsString::from_vec([begin, &tail].concat())
}

/// Everything in a file, unless it has more than this. Whatever is no file is refused: a pipe might never answer, and
/// a device never end. Some files of the kernel say that they have nothing, so that it is also counted.
pub fn read_small(path: &Path, most: u64) -> Result<Vec<u8>> {
    let refused = || Error::new(ErrorKind::InvalidData, "this is no file, or it is too large");
    let flags = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    let file = std::fs::File::options().read(true).custom_flags(flags).open(path)?;
    let about = file.metadata()?;
    if !about.is_file() || about.len() > most {
        return Err(refused());
    }
    let mut bytes = Vec::with_capacity(about.len() as usize);
    file.take(most + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most { Err(refused()) } else { Ok(bytes) }
}

/// So many bytes at most, and no half letter at the end.
fn cut(text: &[u8], most: usize) -> &[u8] {
    let mut end = text.len().min(most);
    while end < text.len() && end > 0 && text[end] & 0xC0 == 0x80 {
        end -= 1;
    }
    &text[..end]
}

/// Whether the new name finds the file itself, because a disk such as that of a stick does not tell `a` from
/// `A`. Two names of one file are something else: then the folder has both.
fn is_same_file(from: &Path, to: &Path) -> bool {
    let number = |path: &Path| path.symlink_metadata().ok().map(|data| (data.dev(), data.ino()));
    let has_name = |folder: &Path| {
        let files = folder.read_dir().into_iter().flatten().flatten();
        files.into_iter().any(|file| Some(file.file_name().as_os_str()) == to.file_name())
    };
    number(from).is_some_and(|one| number(to) == Some(one)) && !to.parent().is_none_or(has_name)
}

/// For what has no other name for a moment. It is not one that a copy has: those that are left over are removed later.
fn only_name(folder: &Path) -> PathBuf {
    let mut name = hidden_name(folder).into_os_string();
    name.push("-old");
    name.into()
}

/// Gives something a name, unless there is something with this name.
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Err(_) if is_same_file(from, to) => {
            // To such a disk both are one name, and it would change nothing.
            let between = only_name(to.parent().ok_or(ErrorKind::InvalidInput)?);
            std::fs::rename(from, &between)?;
            rename_new(&between, to).inspect_err(|_| _ = std::fs::rename(&between, from))
        }
        // Not every file system can look and rename in one step.
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            if to.symlink_metadata().is_ok() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(from, to)
        }
        result => Ok(result?),
    }
}

/// Gives something a name in one step, so that there is always one of them. What had the name before is then
/// where the new one was.
pub fn change_places(new: &Path, place: &Path) -> Result<()> {
    match renameat_with(CWD, new, CWD, place, RenameFlags::EXCHANGE) {
        Err(Errno::NOENT) => std::fs::rename(new, place),
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            let old = only_name(new.parent().ok_or(ErrorKind::InvalidInput)?);
            std::fs::rename(place, &old)?;
            std::fs::rename(new, place).inspect_err(|_| _ = std::fs::rename(&old, place))?;
            std::fs::rename(old, new)
        }
        result => Ok(result?),
    }
}

/// Tries one name after the other until one is free.
fn with_free_name(
    folder: &Path,
    name: &OsStr,
    is_folder: bool,
    mut take: impl FnMut(&Path) -> Result<()>,
) -> Result<PathBuf> {
    let mut name = name.to_os_string();
    loop {
        let path = folder.join(&name);
        match take(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => name = next_name(&name, is_folder),
            Err(error) => return Err(error),
        }
    }
}

/// A name for what is not complete yet. Nobody sees it on the desktop. Another computer can copy to the same
/// disk, and one that has lost its power can have left something there: no two of them have the same.
fn hidden_name(folder: &Path) -> PathBuf {
    let number = RandomState::new().build_hasher().finish();
    folder.join(format!(".plumora-{}-{number:016x}", std::process::id()))
}

/// Whether something has exactly such a name.
fn is_hidden_name(name: &OsStr) -> bool {
    let name = name.to_str().and_then(|name| name.strip_prefix(".plumora-")?.split_once('-'));
    name.is_some_and(|(program, number)| {
        let is_program = !program.is_empty() && program.bytes().all(|byte| byte.is_ascii_digit());
        is_program && number.len() == 16 && number.bytes().all(|byte| b"0123456789abcdef".contains(&byte))
    })
}

fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|data| data.is_dir())
}

/// Whether two ways lead to the same folder.
fn is_same(one: &Path, other: &Path) -> bool {
    let number = |path: &Path| path.metadata().ok().map(|data| (data.dev(), data.ino()));
    number(one).is_some_and(|one| number(other) == Some(one))
}

fn is_already_in(source: &Path, folder: &Path) -> bool {
    source.parent().is_some_and(|parent| is_same(parent, folder))
}

/// Whether something in a folder can be moved there without a copy.
pub fn is_same_disk(source: &Path, folder: &Path) -> bool {
    disk_of(source).is_ok_and(|one| folder.metadata().is_ok_and(|folder| folder.dev() == one))
}

/// The number of a disk. That of a plain file is not asked for: where one file system lies above another, as
/// on a system that runs from a stick, it is a different one than that of its folder.
fn disk_of(path: &Path) -> Result<u64> {
    let own = path.symlink_metadata()?;
    if own.is_dir() {
        return Ok(own.dev());
    }
    let folder =
        path.parent().filter(|folder| !folder.as_os_str().is_empty()).ok_or(ErrorKind::InvalidInput)?;
    Ok(folder.metadata()?.dev())
}

// ---- Jobs

/// The names that are taken in the folder already.
pub fn clashes(job: &Job) -> Vec<OsString> {
    let sources = job.sources.iter().filter(|source| !is_already_in(source, &job.folder));
    let names =
        sources.filter(|source| source.symlink_metadata().is_ok()).filter_map(|source| source.file_name());
    names.filter(|name| job.folder.join(name).symlink_metadata().is_ok()).map(OsStr::to_os_string).collect()
}

/// Copies or moves everything into a folder. What fails stays where it was, and nothing of it is left there.
pub fn run(job: &Job, progress: &Progress) -> Outcome {
    remove::clear_left_overs(job, SystemTime::now());
    let is_copied = |source: &&PathBuf| job.way == Way::Copy || !is_same_disk(source, &job.folder);
    let all = job.sources.iter().filter(is_copied).map(|source| copy::size_of(source, progress)).sum();
    progress.all.store(all, Relaxed);
    let mut outcome = Outcome::default();
    // Two of the same name can come from two folders. The second is no clash with what was there before.
    let mut own = Vec::new();
    for source in &job.sources {
        let before = outcome.steps.len();
        let result = put(job, source, &mut own, progress, &mut outcome.steps);
        if result.is_err() && matches!(&outcome.steps[before..], [Step::Trashed { .. }]) {
            // The new one did not come, so the old one keeps its place.
            let steps = outcome.steps.split_off(before);
            if !undo(steps.clone(), &job.date).failures.is_empty() {
                outcome.steps.extend(steps);
            }
        }
        if !outcome.add(source, result) {
            break;
        }
    }
    // Whoever hears that it is done takes the stick out.
    let is_far = job.sources.iter().any(|source| !is_same_disk(source, &job.folder));
    if job.way == Way::Copy
        && is_far
        && !outcome.steps.is_empty()
        && let Err(error) = copy::write_out(&job.folder)
    {
        outcome.failures.push(Failure { path: job.folder.clone(), error });
    }
    outcome
}

fn put(
    job: &Job,
    source: &Path,
    own: &mut Vec<PathBuf>,
    progress: &Progress,
    steps: &mut Vec<Step>,
) -> Result<()> {
    progress.go_on(0)?;
    let name = source.file_name().ok_or(ErrorKind::InvalidInput)?;
    let is_folder = source.symlink_metadata()?.is_dir();
    let is_there = is_already_in(source, &job.folder);
    if is_there && job.way == Way::Move {
        return Ok(());
    }
    if is_folder && job.folder.canonicalize()?.starts_with(source.canonicalize()?) {
        // Into itself.
        return Err(ErrorKind::InvalidInput.into());
    }
    let wanted = job.folder.join(name);
    // On some disks `A` and `a` are the same name.
    let is_own = own.iter().any(|own| *own == wanted || is_same(own, &wanted));
    let clash = if is_there || is_own { Clash::Both } else { job.clash };
    let mut old = wanted.symlink_metadata().is_ok().then_some(wanted);
    match clash {
        Clash::Skip if old.is_some() => return Ok(()),
        Clash::Both => old = None,
        // What holds the new one cannot go away before it.
        _ => old = old.filter(|old| !source.starts_with(old)),
    }
    let mut make_room = |steps: &mut Vec<Step>| -> Result<()> {
        if let Some(old) = old.take() {
            steps.push(trash::put(&old, &job.date)?);
        }
        Ok(())
    };

    if job.way == Way::Move {
        // Better nothing than two files, of which one cannot go away.
        let parent = source.parent().ok_or(ErrorKind::InvalidInput)?;
        rustix::fs::access(parent, rustix::fs::Access::WRITE_OK)?;
    }
    if job.way == Way::Move && is_same_disk(source, &job.folder) {
        make_room(steps)?;
        match with_free_name(&job.folder, name, is_folder, |to| rename_new(source, to)) {
            Ok(to) => {
                own.push(to.clone());
                steps.push(Step::Moved { from: source.to_path_buf(), to });
                return Ok(());
            }
            // The same disk can be there twice, and only a copy goes from one place to the other.
            Err(error) if error.kind() == ErrorKind::CrossesDevices => {}
            Err(error) => return Err(error),
        }
    }
    let hidden = hidden_name(&job.folder);
    let mut copier = Copier::new(progress);
    let copied = copier.copy(source, &hidden).and_then(|()| {
        if job.way == Way::Move {
            // Before the old one goes, the new one has to be on the disk.
            copy::write_out(&job.folder)?;
        }
        make_room(steps)?;
        with_free_name(&job.folder, name, is_folder, |to| rename_new(&hidden, to))
    });
    let to = match copied {
        Ok(to) => to,
        Err(error) => {
            copy::remove_own(&hidden);
            return Err(error);
        }
    };
    own.push(to.clone());
    if job.way == Way::Copy {
        steps.push(Step::Made(to));
        return Ok(());
    }
    // The new name has to be on the disk too, else the power can go and the only copy is a hidden one.
    let removed = copy::write_out(&job.folder).and_then(|()| copier.remove_sources());
    steps.push(match removed {
        // What has gone is only in the new one, and has to come back from there.
        Err(_) if !copier.has_removed => Step::Made(to),
        _ => Step::Moved { from: source.to_path_buf(), to },
    });
    removed
}

/// Puts everything into the trash.
pub fn throw_away(paths: &[PathBuf], date: &str) -> Outcome {
    let mut outcome = Outcome::default();
    for path in paths {
        let result = trash::put(path, date).map(|step| outcome.steps.push(step));
        // On a full disk another one can still go into the trash of its own.
        outcome.add(path, result);
    }
    outcome
}

/// Removes everything for ever. Links go, and what they lead to stays.
pub fn delete(paths: &[PathBuf]) -> Outcome {
    Outcome { failures: paths.iter().flat_map(|path| remove(path)).collect(), ..Outcome::default() }
}

/// Gives a file another name in its folder.
pub fn rename(path: &Path, name: &OsStr) -> Result<Step> {
    if !is_name(name) {
        return Err(ErrorKind::InvalidFilename.into());
    }
    let to = path.with_file_name(name);
    rename_new(path, &to)?;
    Ok(Step::Moved { from: path.to_path_buf(), to })
}

pub fn make_folder(folder: &Path, name: &str) -> Result<PathBuf> {
    with_free_name(folder, OsStr::new(name), true, |path| std::fs::DirBuilder::new().mode(0o777).create(path))
}

/// An empty file, or a copy of a template.
pub fn make_file(folder: &Path, name: &OsStr, template: Option<&Path>) -> Result<PathBuf> {
    let Some(template) = template else {
        return with_free_name(folder, name, false, |path| std::fs::File::create_new(path).map(|_| ()));
    };
    let hidden = hidden_name(folder);
    let made = Copier::new(&Progress::default())
        .copy(&template.canonicalize()?, &hidden)
        .and_then(|()| with_free_name(folder, name, is_folder(&hidden), |path| rename_new(&hidden, path)));
    if made.is_err() {
        copy::remove_own(&hidden);
    }
    made
}

/// Takes back what was done, the last step first. What was copied goes into the trash, not away.
pub fn undo(steps: Vec<Step>, date: &str) -> Outcome {
    let mut outcome = Outcome::default();
    for step in steps.into_iter().rev() {
        let (path, result) = match step {
            Step::Moved { from, to } => (to.clone(), move_back(&to, &from)),
            Step::Trashed { from, to, note } => {
                let result = move_back(&to, &from);
                if result.is_ok() {
                    _ = std::fs::remove_file(note);
                }
                (from, result)
            }
            Step::Made(path) => {
                let result = trash::put(&path, date).map(|_| ());
                (path, result)
            }
        };
        outcome.add(&path, result);
    }
    outcome
}

/// Another one can have taken its name meanwhile; then it comes back with a number.
fn move_back(from: &Path, to: &Path) -> Result<()> {
    let (folder, name) = (to.parent(), to.file_name());
    let (Some(folder), Some(name)) = (folder, name) else { return Err(ErrorKind::InvalidInput.into()) };
    let is_folder = from.symlink_metadata()?.is_dir();
    let result = with_free_name(folder, name, is_folder, |to| rename_new(from, to));
    if !result.as_ref().is_err_and(|error| error.kind() == ErrorKind::CrossesDevices) {
        return result.map(|_| ());
    }
    let hidden = hidden_name(folder);
    let progress = Progress::default();
    let mut copier = Copier::new(&progress);
    let copied = copier.copy(from, &hidden).and_then(|()| {
        copy::write_out(folder)?;
        with_free_name(folder, name, is_folder, |to| rename_new(&hidden, to))
    });
    if let Err(error) = copied {
        copy::remove_own(&hidden);
        return Err(error);
    }
    copy::write_out(folder)?;
    copier.remove_sources()
}

#[cfg(test)]
mod tests;
