//! The file with what was there before the session, so that it comes back even after a crash.

use std::path::Path;
use std::{fs, io};

use plumora_base::write_whole;

/// One setting: where it is and its name, what it was, and what this desktop has made of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub place: String,
    pub key: String,
    pub was: String,
    pub ours: String,
}

/// What cannot be read does not count.
pub fn read(path: &Path) -> Vec<Kept> {
    let text = fs::read_to_string(path).unwrap_or_default();
    let line = |line: &str| {
        let mut parts = line.split('\t').map(str::to_string);
        Some(Kept { place: parts.next()?, key: parts.next()?, was: parts.next()?, ours: parts.next()? })
    };
    text.lines().filter_map(line).collect()
}

/// `gsettings` writes neither a tab nor a new line, but names them.
pub fn write(path: &Path, all: &[Kept]) -> io::Result<()> {
    if all.is_empty() {
        return match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let line = |kept: &Kept| format!("{}\t{}\t{}\t{}\n", kept.place, kept.key, kept.was, kept.ours);
    write_whole(path, all.iter().map(line).collect::<String>().as_bytes())
}
