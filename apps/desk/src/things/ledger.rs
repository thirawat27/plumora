//! Which things are there, and where each of them stands. A thing that has gone keeps its place for when it comes back.

use std::collections::BTreeMap;
use std::env::var_os;
use std::path::PathBuf;

use plumora_base::{complain, write_whole};
use plumora_look::programs::{own_folder, text_of};
use plumora_look::settings::Thing;

const LARGEST: u64 = 1 << 16;

/// The column and the row of a thing, each counted from the nearer edge: 0 stands at the beginning, and -1 at the end. So
/// it stays at its edge on a larger screen, and when a bar moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark(pub i32, pub i32);

impl Default for Mark {
    /// Opposite to where the icons begin.
    fn default() -> Self {
        Self(-1, 0)
    }
}

#[derive(Debug, Default)]
pub struct Ledger {
    there: Vec<Thing>,
    marks: BTreeMap<Thing, Mark>,
    /// The settings do not know yet which things are there.
    is_new: bool,
    /// Nothing for somebody without a home folder.
    file: Option<PathBuf>,
}

impl Ledger {
    pub fn of_session() -> Self {
        let folder = own_folder(&|name| var_os(name), "XDG_STATE_HOME", ".local/state");
        Self::from(folder.map(|folder| folder.join("plumora/desktop-things")))
    }

    pub fn from(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| text_of(file, LARGEST)).unwrap_or_default();
        let read = |line: &str| {
            let mut words = line.split(' ');
            let mark = Mark(words.next()?.parse().ok()?, words.next()?.parse().ok()?);
            Some((Thing::of_word(words.next()?)?, mark))
        };
        Self { marks: text.lines().filter_map(read).collect(), file, ..Self::default() }
    }

    pub fn there(&self) -> &[Thing] {
        &self.there
    }

    pub fn has(&self, thing: Thing) -> bool {
        self.there.contains(&thing)
    }

    pub fn mark(&self, thing: Thing) -> Option<Mark> {
        self.marks.get(&thing).copied()
    }

    /// The settings say which are there, unless something was done here of which they have to hear first.
    pub fn follow(&mut self, there: Vec<Thing>) {
        if !self.is_new {
            self.there = there;
        }
    }

    /// What the settings have to hear.
    pub fn news(&mut self) -> Option<Vec<Thing>> {
        std::mem::take(&mut self.is_new).then(|| self.there.clone())
    }

    /// A place was found for things without one.
    pub fn found(&mut self, new: &[(Thing, Mark)]) {
        if !new.is_empty() {
            self.marks.extend(new.iter().copied());
            self.keep();
        }
    }

    /// Puts things there, or takes those away that have no mark. Says how it was before.
    pub fn set(&mut self, new: &[(Thing, Option<Mark>)]) -> Vec<(Thing, Option<Mark>)> {
        let before = |thing: Thing| self.has(thing).then(|| self.mark(thing).unwrap_or_default());
        let old = new.iter().map(|(thing, _)| (*thing, before(*thing))).collect();
        for (thing, mark) in new {
            let was_there = self.has(*thing);
            if let Some(mark) = mark {
                self.marks.insert(*thing, *mark);
                if !was_there {
                    self.there.push(*thing);
                }
            } else {
                self.there.retain(|it| it != thing);
            }
            self.is_new |= was_there != mark.is_some();
        }
        self.keep();
        old
    }

    fn keep(&mut self) {
        let line = |(thing, Mark(column, row)): (&Thing, &Mark)| format!("{column} {row} {}\n", thing.word());
        let text: String = self.marks.iter().map(line).collect();
        if let Some(Err(error)) = self.file.as_ref().map(|file| write_whole(file, text.as_bytes())) {
            complain!("plumora-desk: the places of the things are not kept: {error}");
            // Once is enough to say it.
            self.file = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use plumora_look::settings::Thing;

    use super::{Ledger, Mark};
    use crate::testing::Disk;

    #[test]
    fn places_are_there_the_next_day() {
        let disk = Disk::new("ledger");
        let file = Some(disk.path("deep/things"));
        let mut ledger = Ledger::from(file.clone());
        ledger.set(&[(Thing::Music, Some(Mark(-1, 2))), (Thing::Note(2), Some(Mark(3, -1)))]);
        ledger.set(&[(Thing::Music, None)]);
        ledger.found(&[(Thing::Calendar, Mark(0, 0))]);
        let again = Ledger::from(file.clone());
        let marks = [Thing::Music, Thing::Note(2), Thing::Calendar, Thing::Computer].map(|thing| again.mark(thing));
        assert_eq!(marks, [Some(Mark(-1, 2)), Some(Mark(3, -1)), Some(Mark(0, 0)), None]);
        fs::write(file.as_ref().unwrap(), "1\n\n1 x music\n2 2 weather\n-4 1 music\n").unwrap();
        let broken = Ledger::from(file);
        assert_eq!((broken.marks.len(), broken.mark(Thing::Music)), (1, Some(Mark(-4, 1))));
    }

    #[test]
    fn what_was_done_can_be_taken_back() {
        let mut ledger = Ledger::default();
        ledger.follow(vec![Thing::Music]);
        assert_eq!(ledger.news(), None);
        let add = ledger.set(&[(Thing::Note(1), Some(Mark(1, 1)))]);
        assert_eq!(
            (add.clone(), ledger.news()),
            (vec![(Thing::Note(1), None)], Some(vec![Thing::Music, Thing::Note(1)]))
        );
        let moved = ledger.set(&[(Thing::Note(1), Some(Mark(2, 2)))]);
        // Where it stands is no setting.
        assert_eq!((moved.clone(), ledger.news()), (vec![(Thing::Note(1), Some(Mark(1, 1)))], None));
        ledger.set(&moved);
        assert_eq!(ledger.mark(Thing::Note(1)), Some(Mark(1, 1)));
        ledger.set(&add);
        // The settings that come now are older than that.
        ledger.follow(vec![Thing::Music, Thing::Note(1)]);
        assert_eq!(ledger.there(), [Thing::Music]);
        assert_eq!((ledger.news(), ledger.news()), (Some(vec![Thing::Music]), None));
    }

    #[test]
    fn it_works_without_a_place_for_the_file() {
        let mut ledger = Ledger::from(Some("/proc/none/things".into()));
        ledger.set(&[(Thing::Music, Some(Mark(1, 1)))]);
        assert_eq!(ledger.mark(Thing::Music), Some(Mark(1, 1)));
    }
}
