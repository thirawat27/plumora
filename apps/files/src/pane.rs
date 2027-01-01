//! One place that the window shows, with what is chosen in it and the places before and after it.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use alovira::{Rect, Vec2};
use plumora_look::Chosen;
use plumora_look::settings::FileOrder as Order;

use crate::bell::Bell;
use crate::entry::{Entry, Place, sort};
use crate::naming::Naming;
use crate::reader::Reader;

/// How all places are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub is_list: bool,
    pub order: Order,
    pub is_turned: bool,
    pub shows_hidden: bool,
    /// What is chosen is shown beside the files.
    pub has_preview: bool,
}

/// What somebody does with the button or the finger that is down.
#[derive(Default)]
pub enum Pull {
    #[default]
    Nothing,
    /// It came down on this one, which was chosen already or not.
    Entry { key: OsString, was_chosen: bool },
    /// From this point of the whole list on, and what was chosen before.
    Around(Vec2, Chosen),
}

pub struct Pane {
    /// Each has another one, also in other tabs.
    pub number: u64,
    pub place: Place,
    before: Vec<Place>,
    after: Vec<Place>,
    reader: Reader,
    bell: Bell,
    /// Everything that is there, as it came.
    all: Vec<Entry>,
    /// What is shown, in its order.
    pub list: Vec<Entry>,
    view: Option<View>,
    pub wrong: Option<ErrorKind>,
    /// Nothing has come yet.
    pub is_new: bool,
    /// More is still looked for.
    pub is_busy: bool,
    pub chosen: Chosen,
    /// These are to be chosen as soon as they are there.
    wanted: HashSet<OsString>,
    pub naming: Option<Naming>,
    /// The name of what gets another one as soon as it is there.
    pub names: Option<OsString>,
    pub pull: Pull,
    /// Where each was drawn last.
    pub spots: Vec<(usize, Rect)>,
    pub columns: usize,
    /// Somebody has gone there with the keys, and wants to see it.
    pub shows: Option<OsString>,
    pub goes_up: bool,
    pub typed: (String, f64),
}

impl Pane {
    pub fn new(number: u64, place: Place, bell: Bell) -> Self {
        Self {
            number,
            reader: Reader::new(place.clone(), bell.clone()),
            place,
            bell,
            before: Vec::new(),
            after: Vec::new(),
            all: Vec::new(),
            list: Vec::new(),
            view: None,
            wrong: None,
            is_new: true,
            is_busy: true,
            chosen: Chosen::default(),
            wanted: HashSet::new(),
            naming: None,
            names: None,
            pull: Pull::Nothing,
            spots: Vec::new(),
            columns: 1,
            shows: None,
            goes_up: false,
            typed: Default::default(),
        }
    }

    pub fn go(&mut self, place: Place) {
        if place == self.place {
            return self.reader.again();
        }
        let old = self.turn_to(place);
        // A search that goes on is one place, and nobody wants to go back through all letters of it.
        if !matches!((&old, &self.place), (Place::Found(one, _), Place::Found(other, _)) if one == other) {
            self.before.push(old);
            self.after.clear();
        }
    }

    fn turn_to(&mut self, place: Place) -> Place {
        self.reader = Reader::new(place.clone(), self.bell.clone());
        let old = std::mem::replace(&mut self.place, place);
        // Going up, one sees from where one came.
        if let (Place::Folder(old), Place::Folder(new)) = (&old, &self.place)
            && let Ok(rest) = old.strip_prefix(new)
        {
            self.wanted = rest.iter().next().map(OsStr::to_os_string).into_iter().collect();
        } else {
            self.wanted.clear();
        }
        (self.all, self.list) = Default::default();
        (self.is_new, self.is_busy, self.wrong, self.goes_up) = (true, true, None, true);
        self.chosen.clear();
        (self.naming, self.names, self.pull, self.shows) = (None, None, Pull::Nothing, None);
        old
    }

    pub fn can_go_back(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_go_on(&self) -> bool {
        !self.after.is_empty()
    }

    pub fn back(&mut self) {
        if let Some(place) = self.before.pop() {
            let old = self.turn_to(place);
            self.after.push(old);
        }
    }

    pub fn on(&mut self) {
        if let Some(place) = self.after.pop() {
            let old = self.turn_to(place);
            self.before.push(old);
        }
    }

    pub fn above(&self) -> Option<PathBuf> {
        match &self.place {
            Place::Folder(folder) => folder.parent().map(Path::to_path_buf),
            Place::Found(folder, _) => Some(folder.clone()),
            Place::Trash => None,
        }
    }

    pub fn again(&self) {
        self.reader.again();
    }

    /// The folder itself has gone, and the nearest one that is still there takes its place.
    fn leave(&mut self) {
        let Place::Folder(folder) = &self.place else { return };
        if let Some(there) = folder.ancestors().skip(1).find(|above| above.is_dir()) {
            let there = Place::Folder(there.to_path_buf());
            _ = self.turn_to(there);
        }
    }

    /// Takes what has come, and brings it into the order that somebody wants.
    pub fn follow(&mut self, view: View) {
        let mut is_other = self.view.replace(view) != Some(view);
        if let Some(seen) = self.reader.take() {
            if seen.wrong == Some(ErrorKind::NotFound) && !self.is_new {
                return self.leave();
            }
            (self.all, self.wrong, self.is_busy, self.is_new) = (seen.entries, seen.wrong, !seen.is_whole, false);
            is_other = true;
        }
        if !is_other {
            return;
        }
        // What was found in hidden folders is wanted as well, unless it is hidden itself.
        self.list = self.all.iter().filter(|entry| view.shows_hidden || !entry.is_hidden()).cloned().collect();
        sort(&mut self.list, view.order, view.is_turned);
        let keys = self.keys();
        self.chosen.keep(&keys);
        let there: Vec<OsString> = keys.iter().filter(|key| self.wanted.contains(*key)).cloned().collect();
        if !there.is_empty() {
            self.shows = there.first().cloned();
            self.chosen.set(there);
            self.wanted.clear();
        }
        if self.naming.as_ref().is_some_and(|naming| !keys.contains(&naming.key)) {
            self.naming = None;
        }
    }

    /// Chooses these when they are there.
    pub fn want(&mut self, paths: &[PathBuf]) {
        let here = self.place.folder();
        let of = paths.iter().filter(|path| path.parent() == here).filter_map(|path| path.file_name());
        self.wanted = of.map(OsStr::to_os_string).collect();
        // They can be there already.
        self.view = None;
        self.reader.again();
    }

    pub fn keys(&self) -> Vec<OsString> {
        self.list.iter().map(|entry| entry.key.clone()).collect()
    }

    pub fn at(&self, key: &OsStr) -> Option<usize> {
        self.list.iter().position(|entry| entry.key == key)
    }

    pub fn of(&self, key: &OsStr) -> Option<&Entry> {
        self.list.iter().find(|entry| entry.key == key)
    }

    /// What is chosen, in its order.
    pub fn taken(&self) -> Vec<&Entry> {
        self.list.iter().filter(|entry| self.chosen.has(&entry.key)).collect()
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.taken().into_iter().map(|entry| entry.path.clone()).collect()
    }

    /// Where the keys go on: the last one that somebody has touched, or else the first one that is chosen.
    pub fn marked(&self) -> Option<&Entry> {
        let last = self.chosen.last().and_then(|key| self.of(key));
        last.or_else(|| self.taken().first().copied())
    }

    /// Also what is hidden.
    pub fn everything(&self) -> impl Iterator<Item = &Entry> {
        self.all.iter()
    }

    /// The only one that is chosen.
    pub fn only(&self) -> Option<&Entry> {
        if self.chosen.count() != 1 {
            return None;
        }
        self.taken().first().copied()
    }

    pub fn choose_first(&mut self) {
        if let Some(key) = self.list.first().map(|first| first.key.clone()).filter(|_| self.chosen.count() == 0) {
            self.chosen.only(&key);
            self.shows = Some(key);
        }
    }

    /// Everything in the folder, also what is hidden.
    pub fn names(&self) -> HashSet<OsString> {
        self.all.iter().map(|entry| entry.name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, Instant};

    use super::{Pane, View};
    use plumora_look::settings::FileOrder as Order;

    use crate::bell::Bell;
    use crate::entry::Place;
    use crate::testing::Disk;

    const VIEW: View =
        View { is_list: false, order: Order::Name, is_turned: false, shows_hidden: false, has_preview: false };

    fn until(pane: &mut Pane, is: impl Fn(&Pane) -> bool) {
        let begun = Instant::now();
        while !is(pane) {
            assert!(begun.elapsed() < Duration::from_secs(10), "it never came");
            std::thread::sleep(Duration::from_millis(5));
            pane.follow(VIEW);
        }
    }

    #[test]
    fn one_goes_through_folders_and_back() {
        let disk = Disk::new("pane");
        fs::create_dir_all(disk.path("a/b")).unwrap();
        fs::write(disk.path(".hidden"), "").unwrap();
        fs::write(disk.path("c"), "").unwrap();
        let mut pane = Pane::new(0, Place::Folder(disk.path("a/b")), Bell::new().unwrap());
        until(&mut pane, |pane| !pane.is_new);
        pane.go(Place::Folder(disk.0.clone()));
        until(&mut pane, |pane| !pane.is_new);
        let names: Vec<_> = pane.list.iter().map(|entry| entry.title.as_str()).collect();
        assert_eq!(names, ["a", "c"]);
        assert_eq!(pane.only().map(|entry| entry.title.as_str()), Some("a"), "from there one came");
        pane.back();
        assert!(pane.can_go_on() && !pane.can_go_back() && pane.place == Place::Folder(disk.path("a/b")));
        pane.on();
        pane.want(&[disk.path("new"), disk.path("c")]);
        fs::write(disk.path("new"), "").unwrap();
        until(&mut pane, |pane| pane.chosen.count() > 0 && pane.list.len() == 3);
        pane.go(Place::Folder(disk.path("a/b")));
        until(&mut pane, |pane| !pane.is_new);
        fs::remove_dir_all(disk.path("a")).unwrap();
        until(&mut pane, |pane| pane.place == Place::Folder(disk.0.clone()));
    }

    #[test]
    fn letters_of_a_search_are_no_places_of_their_own() {
        let disk = Disk::new("letters");
        let mut pane = Pane::new(0, Place::Folder(disk.0.clone()), Bell::new().unwrap());
        for text in ["a", "ab"] {
            pane.go(Place::Found(disk.0.clone(), text.into()));
        }
        pane.back();
        assert_eq!(pane.place, Place::Folder(disk.0.clone()));
        assert_eq!(pane.above().as_deref(), disk.0.parent());
    }
}
