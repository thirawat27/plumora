//! What is to be done, and what has become of it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use plumora_files::Trashed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Copy,
    Move,
}

/// One file or folder, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub from: PathBuf,
    /// The folder in which it will be.
    pub into: PathBuf,
    /// How it is called there.
    pub name: OsString,
}

impl Item {
    pub fn goal(&self) -> PathBuf {
        self.into.join(&self.name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub kind: Kind,
    pub items: Vec<Item>,
}

impl Job {
    /// All of them go into one folder and keep their names.
    pub fn into_folder(kind: Kind, from: &[PathBuf], into: &Path) -> Self {
        let item = |from: &PathBuf| {
            let name = from.file_name()?.to_os_string();
            Some(Item { from: from.clone(), into: into.to_path_buf(), name })
        };
        Self { kind, items: from.iter().filter_map(item).collect() }
    }

    /// Each goes to a place of its own.
    pub fn to_places(kind: Kind, all: &[(PathBuf, PathBuf)]) -> Self {
        let item = |(from, to): &(PathBuf, PathBuf)| {
            Some(Item { from: from.clone(), into: to.parent()?.to_path_buf(), name: to.file_name()?.to_os_string() })
        };
        Self { kind, items: all.iter().filter_map(item).collect() }
    }
}

/// What has become of a job. The paths are those at the top of what is new.
#[derive(Debug, Default)]
pub struct Report {
    /// What was not there before and is a copy.
    pub made: Vec<PathBuf>,
    /// Where something was, and where it is now.
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// What was in the way. It is in the trash now.
    pub replaced: Vec<Trashed>,
    /// What stays as it was, with what went wrong.
    pub failed: Vec<(PathBuf, std::io::Error)>,
    /// Somebody wanted to leave these out.
    pub skipped: Vec<PathBuf>,
    /// Files that somebody wrote into all the time, so the copy may be a little of each.
    pub restless: Vec<PathBuf>,
    /// Somebody has stopped it before its end.
    pub is_stopped: bool,
}

impl Report {
    /// Whether everything was done that was wanted.
    pub fn is_whole(&self) -> bool {
        self.failed.is_empty() && !self.is_stopped
    }
}
