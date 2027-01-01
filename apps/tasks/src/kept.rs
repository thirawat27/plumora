//! How somebody has left the window, so that it is the same the next time. It is in a small file of its own.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use plumora_base::{complain, write_whole};
use plumora_look::programs::{own_folder, text_of};

use crate::columns::Column;

/// How often it can look, in thousandths of a second.
pub const EVERY: [u64; 4] = [500, 1000, 2000, 5000];
/// Much more than it ever has.
const LARGEST: u64 = 1 << 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// One of [`EVERY`].
    pub every: u64,
    pub is_tree: bool,
    /// Nothing as long as the window decides.
    pub columns: Option<Vec<Column>>,
}

impl Default for Kept {
    fn default() -> Self {
        Self { every: 2000, is_tree: false, columns: None }
    }
}

pub fn place() -> Option<PathBuf> {
    Some(own_folder(&|name| std::env::var_os(name), "XDG_STATE_HOME", ".local/state")?.join("plumora/tasks"))
}

impl Kept {
    pub fn load(place: &Path) -> Self {
        text_of(place, LARGEST).map(|text| Self::read(&text)).unwrap_or_default()
    }

    pub fn save(&self, place: &Path) {
        let folder = place.parent().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound));
        let saved = folder.and_then(std::fs::create_dir_all).and_then(|()| write_whole(place, self.write().as_bytes()));
        if let Err(error) = saved {
            complain!("plumora-tasks: {error}");
        }
    }

    pub fn every(&self) -> Duration {
        Duration::from_millis(self.every)
    }

    /// What nobody understands is as it usually is.
    fn read(text: &str) -> Self {
        let mut kept = Self::default();
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            match (name.trim(), value.trim()) {
                ("every", value) => {
                    let every = value.parse().ok().filter(|every| EVERY.contains(every));
                    kept.every = every.unwrap_or(kept.every);
                }
                ("tree", value) => kept.is_tree = value == "true",
                ("columns", value) => {
                    kept.columns = Some(value.split_whitespace().filter_map(Column::called).collect())
                }
                _ => {}
            }
        }
        kept
    }

    fn write(&self) -> String {
        let mut text = format!("every = {}\ntree = {}\n", self.every, self.is_tree);
        if let Some(columns) = &self.columns {
            let words: Vec<&str> = columns.iter().map(|column| column.word()).collect();
            text += &format!("columns = {}\n", words.join(" "));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::Kept;
    use crate::columns::Column;

    #[test]
    fn it_is_the_same_the_next_time() {
        for columns in [None, Some(vec![]), Some(vec![Column::Id, Column::Command])] {
            let kept = Kept { every: 500, is_tree: true, columns };
            assert_eq!(Kept::read(&kept.write()), kept);
        }
        let folder = std::env::temp_dir().join(format!("plumora-tasks-kept-{}", std::process::id()));
        let (place, kept) = (folder.join("a/tasks"), Kept { every: 5000, ..Kept::default() });
        assert_eq!(Kept::load(&place), Kept::default());
        kept.save(&place);
        assert_eq!(Kept::load(&place), kept);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_broken_file_is_no_trouble() {
        assert_eq!(Kept::read("every = 7\ntree = maybe\nodd\n= 3\nevery = x\n"), Kept::default());
        assert_eq!(Kept::read("columns = user odd command\n").columns, Some(vec![Column::User, Column::Command]));
    }
}
