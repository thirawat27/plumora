//! Which icons are chosen, by the names of their files.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    names: HashSet<OsString>,
    /// Where the arrows go on, and where a row of icons begins that Shift chooses.
    last: Option<OsString>,
    from: Option<OsString>,
}

impl Chosen {
    pub fn has(&self, name: &OsStr) -> bool {
        self.names.contains(name)
    }

    pub fn count(&self) -> usize {
        self.names.len()
    }

    pub fn last(&self) -> Option<&OsStr> {
        self.last.as_deref()
    }

    /// In the order of all.
    pub fn of(&self, all: &[OsString]) -> Vec<OsString> {
        all.iter().filter(|name| self.has(name)).cloned().collect()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn only(&mut self, name: &OsStr) {
        self.set([name.to_os_string()]);
        (self.last, self.from) = (Some(name.into()), Some(name.into()));
    }

    pub fn set(&mut self, names: impl IntoIterator<Item = OsString>) {
        self.names = names.into_iter().collect();
        // The arrows do not go on from something that is no longer chosen.
        for one in [&mut self.last, &mut self.from] {
            one.take_if(|one| !self.names.contains(one));
        }
    }

    /// As with Ctrl.
    pub fn turn(&mut self, name: &OsStr) {
        if !self.names.remove(name) {
            self.names.insert(name.to_os_string());
        }
        (self.last, self.from) = (Some(name.into()), Some(name.into()));
    }

    /// As with Shift: everything from where it began up to this one.
    pub fn until(&mut self, name: &OsStr, all: &[OsString]) {
        let place = |name: &OsStr| all.iter().position(|one| one == name);
        let from = self.from.as_deref().and_then(place);
        let (Some(from), Some(to)) = (from, place(name)) else { return self.only(name) };
        self.set(all[from.min(to)..=from.max(to)].iter().cloned());
        self.last = Some(name.into());
    }

    pub fn rename(&mut self, from: &OsStr, to: &OsStr) {
        if self.names.remove(from) {
            self.names.insert(to.to_os_string());
        }
        for one in [&mut self.last, &mut self.from] {
            if one.as_deref() == Some(from) {
                *one = Some(to.to_os_string());
            }
        }
    }

    /// Others have gone.
    pub fn keep(&mut self, all: &[OsString]) {
        self.names.retain(|name| all.contains(name));
        for one in [&mut self.last, &mut self.from] {
            one.take_if(|name| !all.contains(name));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};

    use super::Chosen;

    fn all() -> Vec<OsString> {
        ["a", "b", "c", "d"].map(OsString::from).to_vec()
    }

    #[test]
    fn one_or_several_are_chosen() {
        let mut chosen = Chosen::default();
        chosen.until(OsStr::new("c"), &all());
        assert_eq!(chosen.of(&all()), ["c"]);
        chosen.until(OsStr::new("a"), &all());
        assert_eq!(chosen.of(&all()), ["a", "b", "c"]);
        // It goes on from where it began, and not from the last one.
        chosen.until(OsStr::new("d"), &all());
        assert_eq!(chosen.of(&all()), ["c", "d"]);
        chosen.turn(OsStr::new("c"));
        chosen.turn(OsStr::new("a"));
        assert_eq!((chosen.of(&all()), chosen.last()), (vec!["a".into(), "d".into()], Some(OsStr::new("a"))));
        chosen.only(OsStr::new("b"));
        assert_eq!(chosen.of(&all()), ["b"]);
    }

    #[test]
    fn a_file_that_goes_is_no_longer_chosen() {
        let mut chosen = Chosen::default();
        chosen.only(OsStr::new("a"));
        chosen.turn(OsStr::new("b"));
        chosen.rename(OsStr::new("b"), OsStr::new("x"));
        chosen.keep(&["x".into()]);
        assert_eq!((chosen.count(), chosen.last()), (1, Some(OsStr::new("x"))));
        chosen.keep(&[]);
        assert_eq!(chosen, Chosen::default());
    }
}
