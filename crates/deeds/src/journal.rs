//! What is going on, written down before it happens. Whoever finds it after an interruption can go on or tidy up.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use plumora_base::{escaped, unescaped};
use plumora_programs::{own_folder, text_of};
use rustix::fs::{FlockOperation, flock};

use crate::job::{Item, Job, Kind};
use crate::partner::Answer;

const FIRST: &str = "plumora-deeds 1";
const END: &str = "begins";
/// A longer one is not read. That is more than a million files at once.
const LARGEST: u64 = 256 << 20;

/// How something is called until all of it is there.
const BEFORE: &str = ".plumora-";
const AFTER: &str = ".part";

/// The journal of a job, which nobody else touches as long as this lives.
#[derive(Debug)]
pub struct Journal {
    file: File,
    path: PathBuf,
    id: u64,
}

/// What was decided about an item before it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Begun {
    pub(crate) name: OsString,
    /// What is there still has to go into the trash for it.
    pub(crate) replaces: bool,
    /// It comes into a folder that was there before.
    pub(crate) joins: bool,
    /// All of it is there, and only the original has still to go.
    pub(crate) is_there: bool,
    pub(crate) is_done: bool,
}

/// A job that was interrupted.
#[derive(Debug)]
pub struct Left {
    pub job: Job,
    pub(crate) begun: Vec<Option<Begun>>,
    pub(crate) for_all: Option<Answer>,
    /// Folders that it made in others that were there before.
    pub(crate) made: HashSet<PathBuf>,
    pub(crate) journal: Journal,
}

/// Where they are, for the person who is logged in.
pub fn folder_of_journals() -> Option<PathBuf> {
    let variable = |name: &str| std::env::var_os(name);
    own_folder(&variable, "XDG_STATE_HOME", ".local/state").map(|state| state.join("plumora/deeds"))
}

impl Journal {
    pub fn begin(folder: &Path, job: &Job) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let id = RandomState::new().hash_one(std::process::id());
        let path = folder.join(format!("{id:016x}"));
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
        flock(&file, FlockOperation::NonBlockingLockExclusive)?;
        let kind = if job.kind == Kind::Copy { "copy" } else { "move" };
        let mut text = format!("{FIRST}\n{kind}\n");
        for item in &job.items {
            let [from, into, name] = [item.from.as_os_str(), item.into.as_os_str(), &item.name].map(escaped);
            _ = writeln!(text, "item {from} {into} {name}");
        }
        _ = writeln!(text, "{END}");
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        File::open(folder)?.sync_all()?;
        Ok(Self { file, path, id })
    }

    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    /// It is on the disk after this.
    pub(crate) fn note(&mut self, line: &str) -> io::Result<()> {
        self.file.write_all(format!("{line}\n").as_bytes())?;
        self.file.sync_data()
    }

    pub(crate) fn end(self) {
        // A journal that stays is read again, and then there is nothing left to do.
        _ = fs::remove_file(&self.path);
    }
}

impl Drop for Journal {
    /// A program that is just being started has the same file open for a moment, and would hold it on.
    fn drop(&mut self) {
        _ = flock(&self.file, FlockOperation::Unlock);
    }
}

/// The jobs that nobody works on any more, the oldest first.
pub fn left(folder: &Path) -> Vec<Left> {
    let paths = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path());
    let mut all: Vec<_> = paths.filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok(), path))).collect();
    all.sort();
    all.into_iter().filter_map(|(_, path)| read(&path)).collect()
}

fn read(path: &Path) -> Option<Left> {
    let id = u64::from_str_radix(path.file_name()?.to_str()?, 16).ok()?;
    let file = OpenOptions::new().read(true).append(true).open(path).ok()?;
    flock(&file, FlockOperation::NonBlockingLockExclusive).ok()?;
    let known = text_of(path, LARGEST).and_then(|text| parse(&text));
    let Some((job, begun, for_all, made)) = known else {
        // Its first lines never came to the disk, so nothing was begun. A new one may still be written.
        let age = file.metadata().ok()?.modified().ok()?.elapsed().ok()?;
        if age > Duration::from_secs(60) {
            _ = fs::remove_file(path);
        }
        return None;
    };
    Some(Left { job, begun, for_all, made, journal: Journal { file, path: path.to_path_buf(), id } })
}

type Parsed = (Job, Vec<Option<Begun>>, Option<Answer>, HashSet<PathBuf>);

fn parse(text: &str) -> Option<Parsed> {
    let mut lines = text.split_inclusive('\n').filter_map(|line| line.strip_suffix('\n'));
    if lines.next()? != FIRST {
        return None;
    }
    let kind = match lines.next()? {
        "copy" => Kind::Copy,
        "move" => Kind::Move,
        _ => return None,
    };
    let mut items = Vec::new();
    loop {
        let line = lines.next()?;
        if line == END {
            break;
        }
        let mut parts = line.strip_prefix("item ")?.split(' ').map(unescaped);
        let (from, into, name) = (parts.next()?.into(), parts.next()?.into(), parts.next()?);
        items.push(Item { from, into, name });
    }
    let mut begun: Vec<Option<Begun>> = vec![None; items.len()];
    let (mut for_all, mut made) = (None, HashSet::new());
    for line in lines {
        let parts: Vec<&str> = line.split(' ').collect();
        let place = |number: &str| number.parse().ok().filter(|at: &usize| *at < items.len());
        match parts.as_slice() {
            ["begin", number, how, name] => {
                let name = unescaped(name);
                let (replaces, joins) = (*how == "replace", *how == "join");
                begun[place(number)?] = Some(Begun { name, replaces, joins, is_there: false, is_done: false });
            }
            ["free", number] => begun[place(number)?].as_mut()?.replaces = false,
            ["there", number] => begun[place(number)?].as_mut()?.is_there = true,
            ["done", number] => begun[place(number)?].as_mut()?.is_done = true,
            ["folder", path] => _ = made.insert(unescaped(path).into()),
            ["all", answer] => {
                for_all = match *answer {
                    "replace" => Some(Answer::Replace),
                    "both" => Some(Answer::KeepBoth),
                    "skip" => Some(Answer::Skip),
                    _ => None,
                }
            }
            // The last line may be only half there.
            _ => break,
        }
    }
    Some((Job { kind, items }, begun, for_all, made))
}

/// The name under which a file is written that will be called `name`.
pub(crate) fn temporary(id: u64, name: &OsStr) -> OsString {
    // The same one again after an interruption, so that it goes on.
    let hash = name
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{BEFORE}{id:016x}-{hash:016x}{AFTER}").into()
}

impl Left {
    /// Nobody wants it to go on. What is half written goes, and everything else stays as it is.
    pub fn forget(self) {
        let begins = format!("{BEFORE}{:016x}-", self.journal.id);
        for (item, begun) in self.job.items.iter().zip(&self.begun) {
            let Some(begun) = begun.as_ref().filter(|begun| !begun.is_done) else { continue };
            tidy(&item.into, &begins, false);
            tidy(&item.into.join(&begun.name), &begins, true);
        }
        self.journal.end();
    }
}

fn tidy(folder: &Path, begins: &str, is_deep: bool) {
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        // What a link names was never written by this.
        if is_deep && !fs::symlink_metadata(&folder).is_ok_and(|is| is.is_dir()) {
            continue;
        }
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && is_deep {
                waiting.push(entry.path());
            } else if !kind.is_dir() && entry.file_name().to_string_lossy().starts_with(begins) {
                _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::ffi::OsStringExt;
    use std::path::Path;

    use super::{Begun, Journal, left, parse, temporary};
    use crate::job::{Job, Kind};
    use crate::partner::Answer;

    #[test]
    fn a_journal_is_read_again_when_nobody_has_it() {
        let folder = std::env::temp_dir().join(format!("plumora-journal-{}", std::process::id()));
        let odd = Path::new("/from").join(OsString::from_vec(b"a b\n\xff%".to_vec()));
        let job = Job::into_folder(Kind::Move, &[odd, "/from/ก".into()], Path::new("/to there"));
        let mut journal = Journal::begin(&folder, &job).unwrap();
        journal.note("begin 0 replace a%20c").unwrap();
        journal.note("all both").unwrap();
        assert!(left(&folder).is_empty(), "it is still written");
        drop(journal);
        let mut all = left(&folder);
        let one = all.pop().unwrap();
        assert_eq!((one.job.clone(), one.for_all, all.len()), (job, Some(Answer::KeepBoth), 0));
        let begun = Begun { name: "a c".into(), replaces: true, joins: false, is_there: false, is_done: false };
        assert_eq!(one.begun, [Some(begun), None]);
        one.forget();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_program_that_is_being_started_does_not_hold_a_journal() {
        let folder = std::env::temp_dir().join(format!("plumora-journal-held-{}", std::process::id()));
        let job = Job::into_folder(Kind::Copy, &["/from/a".into()], Path::new("/to"));
        let journal = Journal::begin(&folder, &job).unwrap();
        // What such a program has until it is there.
        let same = journal.file.try_clone().unwrap();
        drop(journal);
        assert_eq!(left(&folder).len(), 1);
        drop(same);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn half_a_journal_is_no_journal_but_half_a_line_does_no_harm() {
        assert!(parse("plumora-deeds 1\nmove\nitem /a /b").is_none());
        assert!(parse("plumora-deeds 1\nmove\nitem /a /b a\nbegi").is_none());
        let whole = "plumora-deeds 1\nmove\nitem /a /b a\nbegins\nbegin 0 new a\ndone ";
        let (_, begun, ..) = parse(whole).unwrap();
        assert!(!begun[0].as_ref().unwrap().is_done);
    }

    #[test]
    fn the_longest_name_has_a_short_one_until_then() {
        let long = OsString::from("x".repeat(255));
        assert!(temporary(u64::MAX, &long).len() < 60);
        assert_ne!(temporary(1, &long), temporary(1, "x".as_ref()));
    }
}
