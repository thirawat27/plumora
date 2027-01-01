//! Shortcuts among the icons. A window of its own makes and changes them.

use std::ffi::{OsStr, OsString};

use plumora_base::place_of;
use plumora_look::Desktop;
use plumora_look::programs::run;

use super::files::{File, Kind};
use super::state::Icons;

const WINDOW: &str = "plumora-shortcut";

impl Icons {
    /// Something that starts a program or leads somewhere else.
    pub(super) fn is_shortcut(&self, file: &File) -> bool {
        matches!(file.kind, Kind::Program(_)) || self.path(&file.name).is_some_and(|path| path.is_symlink())
    }

    pub(super) fn new_shortcut(&mut self, desktop: &Desktop) {
        let cell = self.grid.as_ref().and_then(|grid| Some(grid.at(self.clicked)).filter(|cell| self.is_free(*cell)));
        self.expected = cell.map(|cell| (cell, self.names()));
        self.show_window(None, desktop);
    }

    pub(super) fn change_shortcut(&mut self, desktop: &Desktop) {
        let one = self.chosen.of(&self.shown()).pop();
        if let Some(path) = one.and_then(|name| self.path(&name)) {
            self.show_window(Some(path.into()), desktop);
        }
    }

    fn show_window(&mut self, file: Option<OsString>, desktop: &Desktop) {
        let words: Vec<OsString> = [place_of(WINDOW).into()].into_iter().chain(file).collect();
        self.say(run(&words), OsStr::new(WINDOW), desktop);
    }

    /// The new shortcut comes where somebody has asked for it.
    pub(super) fn place_expected(&mut self) {
        let Some((cell, before)) = &self.expected else { return };
        let mut new = self.seen.files.iter().filter(|file| !before.contains(&file.name));
        let Some(name) = new.find(|file| self.is_shortcut(file)).map(|file| file.name.clone()) else { return };
        if self.is_free(*cell) {
            self.places.set(&[(name, Some(*cell))]);
        }
        self.expected = None;
    }
}
