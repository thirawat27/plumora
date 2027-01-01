//! Remembers where each icon stands, by the name of its file.

use std::collections::HashMap;
use std::env::var_os;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use plumora_base::{complain, escaped, unescaped, write_whole};
use plumora_look::programs::{own_folder, text_of};

use super::grid::Cell;
use crate::things::ledger::Ledger;

const LARGEST: u64 = 4 << 20;

#[derive(Debug, Default)]
pub struct Places {
    all: HashMap<OsString, Cell>,
    /// Nothing for somebody without a home folder.
    file: Option<PathBuf>,
    /// The places of the things are kept in a file of their own.
    pub things: Ledger,
}

impl Places {
    pub fn of_session() -> Self {
        let folder = own_folder(&|name| var_os(name), "XDG_STATE_HOME", ".local/state");
        let icons = Self::from(folder.map(|folder| folder.join("plumora/desktop-icons")));
        Self { things: Ledger::of_session(), ..icons }
    }

    pub fn from(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| text_of(file, LARGEST)).unwrap_or_default();
        let read = |line: &str| {
            let mut words = line.split(' ');
            let cell = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
            Some((unescaped(words.next().filter(|name| !name.is_empty())?), cell))
        };
        Self { all: text.lines().filter_map(read).collect(), file, things: Ledger::default() }
    }

    pub fn of(&self, name: &OsStr) -> Option<Cell> {
        self.all.get(name).copied()
    }

    /// Several at once. Nobody else is there any more: a file that has gone may come back, and then finds another place.
    pub fn set(&mut self, new: &[(OsString, Option<Cell>)]) {
        for (name, cell) in new {
            self.all.remove(name);
            if let Some(cell) = cell {
                self.all.retain(|_, other| other != cell);
                self.all.insert(name.clone(), *cell);
            }
        }
        self.keep();
    }

    /// A file has another name now.
    pub fn rename(&mut self, from: &OsStr, to: &OsStr) {
        if let Some(cell) = self.all.remove(from) {
            self.all.insert(to.to_os_string(), cell);
            self.keep();
        }
    }

    fn keep(&mut self) {
        let mut lines: Vec<String> =
            self.all.iter().map(|(name, (column, row))| format!("{column} {row} {}\n", escaped(name))).collect();
        lines.sort();
        if let Some(Err(error)) = self.file.as_ref().map(|file| write_whole(file, lines.concat().as_bytes())) {
            complain!("plumora-desk: the places of the icons are not kept: {error}");
            // Once is enough to say it.
            self.file = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::os::unix::ffi::OsStrExt;

    use super::Places;
    use crate::testing::Disk;

    #[test]
    fn places_are_there_the_next_day() {
        let disk = Disk::new("places");
        let file = Some(disk.path("deep/icons"));
        let odd = OsStr::from_bytes(b"a \n\xff%20").to_os_string();
        let mut places = Places::from(file.clone());
        places.set(&[(odd.clone(), Some((3, 1))), ("ก".into(), Some((0, 2))), ("b".into(), Some((1, 1)))]);
        places.rename(OsStr::new("b"), OsStr::new("c"));
        places.set(&[("new".into(), Some((0, 2)))]);
        let again = Places::from(file.clone());
        let of = |name: &OsString| again.of(name);
        assert_eq!([of(&odd), of(&"ก".into()), of(&"b".into())], [Some((3, 1)), None, None]);
        assert_eq!([of(&"c".into()), of(&"new".into())], [Some((1, 1)), Some((0, 2))]);
        fs::write(file.as_ref().unwrap(), "\n1 2\n1 x a\n-1 2 a\n4 5 a%20b\n1 2 \n").unwrap();
        let broken = Places::from(file);
        assert_eq!((broken.all.len(), broken.of(OsStr::new("a b"))), (1, Some((4, 5))));
    }

    #[test]
    fn it_works_without_a_place_for_the_file() {
        let mut places = Places::from(Some("/proc/none/icons".into()));
        places.set(&[("a".into(), Some((1, 1)))]);
        assert_eq!(places.of(OsStr::new("a")), Some((1, 1)));
    }
}
