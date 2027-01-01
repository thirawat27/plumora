//! The texts of the notes: a file for each. A note that leaves the desktop keeps its text, and comes back with it.

use std::collections::BTreeMap;
use std::env::var_os;
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use plumora_base::{complain, write_whole};
use plumora_look::programs::own_folder;
use plumora_look::settings::{MOST_NOTES, Thing};

/// A note is no book. What is longer was not written here, and stays as it is.
const LARGEST: u64 = 1 << 18;
/// So many letters can be written into one.
pub const LONGEST: usize = 20_000;
/// So long after the last letter it is written down, in seconds.
const PAUSE: f64 = 0.4;
/// When that is tried again after something went wrong.
const AGAIN: f64 = 10.0;

#[derive(Debug, Default)]
pub struct Note {
    pub text: String,
    /// What stands in the file.
    kept: String,
    /// When the text is to be written down.
    due: Option<f64>,
    /// It could not be kept.
    pub is_lost: bool,
    /// There is something in its place that is no note. Nobody writes over it.
    pub is_strange: bool,
}

#[derive(Debug, Default)]
pub struct Notes {
    /// Nothing for somebody without a home folder.
    folder: Option<PathBuf>,
    /// Those that were read, by their numbers.
    all: BTreeMap<u8, Note>,
}

impl Notes {
    pub fn of_session() -> Self {
        let folder = own_folder(&|name| var_os(name), "XDG_STATE_HOME", ".local/state");
        Self::from(folder.map(|folder| folder.join("plumora/notes")))
    }

    pub fn from(folder: Option<PathBuf>) -> Self {
        Self { folder, all: BTreeMap::new() }
    }

    pub fn note(&mut self, number: u8) -> &mut Note {
        let file = file_of(self.folder.as_deref(), number);
        self.all.entry(number).or_insert_with(|| match file.as_deref().map_or(Ok(String::new()), read) {
            Ok(text) => Note { kept: text.clone(), text, ..Note::default() },
            Err(error) => {
                complain!("plumora-desk: note {number} cannot be read: {error}");
                Note { is_strange: true, ..Note::default() }
            }
        })
    }

    /// Somebody has written into it.
    pub fn change(&mut self, number: u8, time: f64) {
        self.note(number).due = Some(time + PAUSE);
    }

    /// Writes down what is due, or all of it if nobody writes any more. Says how long it is until the next one.
    pub fn keep(&mut self, time: f64, is_over: bool) -> Option<f64> {
        let folder = self.folder.as_deref();
        let mut next = None::<f64>;
        for (number, note) in &mut self.all {
            let Some(due) = note.due else { continue };
            // One that could not be kept waits until it is its turn again.
            if due > time && !(is_over && !note.is_lost) {
                next = Some(next.map_or(due - time, |next| next.min(due - time)));
                continue;
            }
            note.due = None;
            if note.is_strange || note.text == note.kept && !note.is_lost {
                continue;
            }
            match write(folder, *number, &note.text) {
                Ok(()) => (note.kept, note.is_lost) = (note.text.clone(), false),
                Err(error) => {
                    if !note.is_lost {
                        complain!("plumora-desk: note {number} is not kept: {error}");
                    }
                    (note.is_lost, note.due) = (true, Some(time + AGAIN));
                    next = Some(next.map_or(AGAIN, |next| next.min(AGAIN)));
                }
            }
        }
        next
    }

    /// Those that have a text, with the first line of it, and those that are on the desktop.
    pub fn listed(&mut self, there: &[Thing]) -> Vec<(u8, String)> {
        let first = |text: &str| text.lines().map(str::trim).find(|line| !line.is_empty()).map(ToString::to_string);
        let of = |number| {
            let line = first(&self.note(number).text);
            line.or_else(|| there.contains(&Thing::Note(number)).then(String::new)).map(|line| (number, line))
        };
        (1..=MOST_NOTES).filter_map(of).collect()
    }

    /// The number of a note that is not there yet and has no text. Nothing when there are too many.
    pub fn new_one(&mut self, there: &[Thing]) -> Option<u8> {
        (1..=MOST_NOTES).find(|number| {
            let note = self.note(*number);
            note.text.trim().is_empty() && !note.is_strange && !there.contains(&Thing::Note(*number))
        })
    }
}

impl Drop for Notes {
    fn drop(&mut self) {
        self.keep(f64::INFINITY, true);
    }
}

fn file_of(folder: Option<&Path>, number: u8) -> Option<PathBuf> {
    Some(folder?.join(format!("{number}.txt")))
}

fn read(file: &Path) -> io::Result<String> {
    match fs::metadata(file) {
        Ok(is) if is.is_file() && is.len() <= LARGEST => fs::read_to_string(file),
        Ok(_) => Err(ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

fn write(folder: Option<&Path>, number: u8, text: &str) -> io::Result<()> {
    let file = file_of(folder, number).ok_or(ErrorKind::NotFound)?;
    if text.is_empty() {
        return fs::remove_file(file).or_else(
            |error| {
                if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) }
            },
        );
    }
    // Nobody else has to read them.
    DirBuilder::new().recursive(true).mode(0o700).create(folder.unwrap_or(Path::new(".")))?;
    write_whole(&file, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use plumora_look::settings::{MOST_NOTES, Thing};

    use super::{AGAIN, Notes, PAUSE};
    use crate::testing::Disk;

    fn type_into(notes: &mut Notes, number: u8, text: &str, time: f64) {
        notes.note(number).text = text.into();
        notes.change(number, time);
    }

    #[test]
    fn a_text_is_written_down_after_a_short_pause() {
        let disk = Disk::new("notes");
        let file = disk.path("notes/1.txt");
        let mut notes = Notes::from(Some(disk.path("notes")));
        type_into(&mut notes, 1, "นม", 10.0);
        assert!(notes.keep(10.1, false).is_some_and(|next| next < PAUSE) && !file.exists());
        type_into(&mut notes, 1, "นม\nไข่", 10.3);
        assert_eq!(notes.keep(10.8, false), None);
        assert_eq!(fs::read_to_string(&file).unwrap(), "นม\nไข่");
        assert_eq!(fs::metadata(disk.path("notes")).unwrap().permissions().mode() & 0o777, 0o700);
        // Without a pause when somebody goes elsewhere, and when the program ends.
        type_into(&mut notes, 1, "a", 11.0);
        notes.keep(11.0, true);
        assert_eq!(fs::read_to_string(&file).unwrap(), "a");
        type_into(&mut notes, 1, "b", 12.0);
        drop(notes);
        assert_eq!(Notes::from(Some(disk.path("notes"))).note(1).text, "b");
    }

    #[test]
    fn a_note_that_goes_keeps_its_text() {
        let disk = Disk::new("put-away");
        let mut notes = Notes::from(Some(disk.0.clone()));
        type_into(&mut notes, 1, "\n  milk \neggs", 0.0);
        assert_eq!(notes.listed(&[Thing::Note(3)]), [(1, "milk".to_string()), (3, String::new())]);
        // A new one is none of those with a text.
        assert_eq!((notes.new_one(&[]), notes.new_one(&[Thing::Note(2)])), (Some(2), Some(3)));
        for number in 1..=MOST_NOTES {
            type_into(&mut notes, number, "x", 0.0);
        }
        assert_eq!(notes.new_one(&[]), None);
        type_into(&mut notes, 4, "", 1.0);
        notes.keep(9.0, false);
        assert!(disk.path("3.txt").exists() && !disk.path("4.txt").exists());
    }

    #[test]
    fn nothing_strange_is_written_over() {
        let disk = Disk::new("strange");
        fs::write(disk.path("1.txt"), [0xff, 0xfe, 0x00]).unwrap();
        fs::create_dir(disk.path("2.txt")).unwrap();
        let mut notes = Notes::from(Some(disk.0.clone()));
        assert!(notes.note(1).is_strange && notes.note(2).is_strange);
        assert_eq!(notes.new_one(&[]), Some(3));
        type_into(&mut notes, 1, "new", 0.0);
        notes.keep(9.0, true);
        assert_eq!(fs::read(disk.path("1.txt")).unwrap(), [0xff, 0xfe, 0x00]);
    }

    #[test]
    fn what_cannot_be_kept_is_tried_again() {
        let disk = Disk::new("full");
        let folder = disk.path("notes");
        fs::write(&folder, "in the way").unwrap();
        let mut notes = Notes::from(Some(folder.clone()));
        // It is no folder, so nothing in it can be read either.
        notes.all.insert(1, super::Note::default());
        type_into(&mut notes, 1, "text", 0.0);
        assert_eq!(notes.keep(1.0, false), Some(AGAIN));
        assert!(notes.note(1).is_lost);
        fs::remove_file(&folder).unwrap();
        assert!(notes.keep(2.0, false).is_some());
        assert_eq!(notes.keep(1.0 + AGAIN, false), None);
        assert!(!notes.note(1).is_lost);
        assert_eq!(fs::read_to_string(folder.join("1.txt")).unwrap(), "text");
    }
}
