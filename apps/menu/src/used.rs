//! Which programs the menu has started, for the list of the last ones and for the order of what is found.

use std::env::var_os;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use plumora_base::complain;
use plumora_base::write_whole;
use plumora_look::programs::text_of;

use crate::disk::own_folder;

const MOST: usize = 200;
const LARGEST: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    /// In seconds since 1970.
    last: u64,
    count: u32,
    id: String,
}

/// The last one is the first.
#[derive(Debug, Default)]
pub struct Used {
    lines: Vec<Line>,
    /// Nothing for somebody without a home folder.
    file: Option<PathBuf>,
}

impl Used {
    pub fn of_session() -> Self {
        let folder = own_folder(&|name| var_os(name), "XDG_STATE_HOME", ".local/state");
        Self::from(folder.map(|folder| folder.join("plumora/started")))
    }

    fn from(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| text_of(file, LARGEST)).unwrap_or_default();
        let read = |line: &str| {
            let mut words = line.splitn(3, ' ');
            let (last, count) = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
            Some(Line { last, count, id: words.next()?.to_string() }).filter(|line| !line.id.is_empty())
        };
        let mut lines: Vec<Line> = text.lines().filter_map(read).take(MOST).collect();
        lines.sort_by_key(|line| u64::MAX - line.last);
        Self { lines, file }
    }

    pub fn last(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|line| line.id.as_str())
    }

    pub fn count(&self, id: &str) -> u32 {
        self.lines.iter().find(|line| line.id == id).map_or(0, |line| line.count)
    }

    pub fn add(&mut self, id: &str) {
        // A name in more than one line would be another one after reading it.
        if id.contains(['\n', '\r']) {
            return;
        }
        let count = self.count(id).saturating_add(1);
        self.lines.retain(|line| line.id != id);
        let last = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
        self.lines.insert(0, Line { last, count, id: id.to_string() });
        self.lines.truncate(MOST);
        let text: String =
            self.lines.iter().map(|line| format!("{} {} {}\n", line.last, line.count, line.id)).collect();
        if let Some(Err(error)) = self.file.as_ref().map(|file| write_whole(file, text.as_bytes())) {
            complain!("plumora-menu: what was started is not kept: {error}");
            // Once is enough to say it.
            self.file = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::Used;

    #[test]
    fn what_was_started_last_comes_first_also_the_next_day() {
        let folder = std::env::temp_dir().join(format!("plumora-menu-used-{}", std::process::id()));
        let file = Some(folder.join("deep/started"));
        let mut used = Used::from(file.clone());
        ["a", "b c", "a", "bad\nname"].iter().for_each(|id| used.add(id));
        let again = Used::from(file.clone());
        fs::write(file.as_ref().unwrap(), "x\n\n5 1 old\n-1 2 c\n9 2 new\n7 1 \n").unwrap();
        let broken = Used::from(file);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(again.last().collect::<Vec<_>>(), ["a", "b c"]);
        assert_eq!((again.count("a"), again.count("b c"), again.count("d")), (2, 1, 0));
        assert_eq!(broken.last().collect::<Vec<_>>(), ["new", "old"]);
    }

    #[test]
    fn it_works_without_a_place_for_the_file() {
        for file in [None, Some("/proc/none/started".into())] {
            let mut used = Used::from(file);
            used.add("a");
            used.add("b");
            assert_eq!(used.last().collect::<Vec<_>>(), ["b", "a"]);
        }
    }
}
