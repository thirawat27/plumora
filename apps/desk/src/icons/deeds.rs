//! What somebody does with the files on the desktop, and how it is taken back. Doing something says what its opposite is,
//! so taking back is doing as well, and can be taken back itself.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use plumora_look::settings::Thing;

use super::grid::Cell;
use super::places::Places;
use crate::things::ledger::Mark;
use plumora_files::put;
use plumora_files::{Trashed, restore, trash};

/// More is not remembered.
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Icons go to these cells, or to wherever there is room.
    Place(Vec<(OsString, Option<Cell>)>),
    /// Both in this folder.
    Rename {
        folder: PathBuf,
        from: OsString,
        to: OsString,
    },
    Trash(Vec<PathBuf>),
    Restore(Vec<Trashed>),
    /// From one place to another, both with the name.
    Move(Vec<(PathBuf, PathBuf)>),
    /// These things stand there, and those without a mark go away.
    Things(Vec<(Thing, Option<Mark>)>),
}

struct Done {
    opposite: Option<Deed>,
    /// What could not be done, with the first thing that went wrong.
    failed: Option<(Deed, Failure)>,
}

#[derive(Debug)]
pub struct Failure {
    /// Of the file.
    pub name: OsString,
    pub error: io::Error,
}

#[derive(Debug, Default)]
pub struct History {
    back: Vec<Deed>,
    forth: Vec<Deed>,
}

impl History {
    pub fn act(&mut self, deed: Deed, places: &mut Places) -> Result<(), Failure> {
        let done = perform(deed, places);
        self.add(done.opposite);
        done.failed.map_or(Ok(()), |(_, failure)| Err(failure))
    }

    /// Something was done in another way, and this is its opposite.
    pub fn add(&mut self, opposite: Option<Deed>) {
        if let Some(opposite) = opposite {
            self.forth.clear();
            self.back.push(opposite);
            if self.back.len() > MOST {
                self.back.remove(0);
            }
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.forth.is_empty()
    }

    pub fn undo(&mut self, places: &mut Places) -> Result<(), Failure> {
        go(&mut self.back, &mut self.forth, places)
    }

    pub fn redo(&mut self, places: &mut Places) -> Result<(), Failure> {
        go(&mut self.forth, &mut self.back, places)
    }
}

fn go(from: &mut Vec<Deed>, to: &mut Vec<Deed>, places: &mut Places) -> Result<(), Failure> {
    let Some(deed) = from.pop() else { return Ok(()) };
    let done = perform(deed, places);
    to.extend(done.opposite);
    let Some((rest, failure)) = done.failed else { return Ok(()) };
    // Somebody can take away what is in its way, and then try again.
    from.push(rest);
    Err(failure)
}

fn perform(deed: Deed, places: &mut Places) -> Done {
    match deed {
        Deed::Place(new) => {
            // Where the others were that have to go for them.
            let old = new.iter().map(|(name, _)| (name.clone(), places.of(name))).collect();
            places.set(&new);
            Done { opposite: Some(Deed::Place(old)), failed: None }
        }
        Deed::Things(new) => {
            let old = places.things.set(&new);
            Done { opposite: Some(Deed::Things(old)), failed: None }
        }
        Deed::Rename { folder, from, to } => match put(&folder.join(&from), &folder.join(&to)) {
            Ok(()) => {
                places.rename(&from, &to);
                Done { opposite: Some(Deed::Rename { folder, from: to, to: from }), failed: None }
            }
            Err(error) => {
                let failure = Failure { name: to.clone(), error };
                Done { opposite: None, failed: Some((Deed::Rename { folder, from, to }, failure)) }
            }
        },
        Deed::Trash(paths) => {
            let (done, failed) = each(paths, |path| trash(path), |path| path.clone());
            Done { opposite: some(done).map(Deed::Restore), failed: failed.map(|(rest, why)| (Deed::Trash(rest), why)) }
        }
        Deed::Restore(all) => {
            let one = |what: &Trashed| restore(what).map(|()| what.from.clone());
            let (done, failed) = each(all, one, |what| what.from.clone());
            Done { opposite: some(done).map(Deed::Trash), failed: failed.map(|(rest, why)| (Deed::Restore(rest), why)) }
        }
        Deed::Move(all) => {
            let one = |(from, to): &(PathBuf, PathBuf)| put(from, to).map(|()| (to.clone(), from.clone()));
            let (done, failed) = each(all, one, |(from, _)| from.clone());
            Done { opposite: some(done).map(Deed::Move), failed: failed.map(|(rest, why)| (Deed::Move(rest), why)) }
        }
    }
}

fn some<T>(all: Vec<T>) -> Option<Vec<T>> {
    (!all.is_empty()).then_some(all)
}

/// Does all that can be done, and says what is left with the first thing that went wrong.
fn each<T, U>(
    all: Vec<T>,
    one: impl Fn(&T) -> io::Result<U>,
    path: impl Fn(&T) -> PathBuf,
) -> (Vec<U>, Option<(Vec<T>, Failure)>) {
    let (mut done, mut rest, mut why) = (Vec::new(), Vec::new(), None);
    for what in all {
        match one(&what) {
            Ok(it) => done.push(it),
            Err(error) => {
                let name = path(&what).file_name().unwrap_or_default().to_os_string();
                why.get_or_insert(Failure { name, error });
                rest.push(what);
            }
        }
    }
    (done, why.map(|why| (rest, why)))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::io::ErrorKind;

    use super::{Deed, History, perform};
    use crate::icons::places::Places;
    use crate::testing::Disk;
    use plumora_files::make_folder;

    #[test]
    fn everything_can_be_taken_back_and_done_again() {
        let disk = Disk::new("deeds");
        let (mut places, mut history) = (Places::default(), History::default());
        fs::write(disk.path("a"), "text").unwrap();
        let place = |cell| Deed::Place(vec![("a".into(), Some(cell))]);
        history.act(place((1, 1)), &mut places).unwrap();
        history.act(place((2, 2)), &mut places).unwrap();
        let rename = Deed::Rename { folder: disk.0.clone(), from: "a".into(), to: "b".into() };
        history.act(rename, &mut places).unwrap();
        assert_eq!((places.of(OsStr::new("b")), disk.path("b").exists()), (Some((2, 2)), true));
        let made = make_folder(&disk.0, "New").unwrap();
        history.add(Some(Deed::Trash(vec![disk.path(made.to_str().unwrap())])));

        // The folder is not put into the real trash here: this one is taken back by hand.
        assert!(matches!(history.back.pop(), Some(Deed::Trash(_))));
        history.undo(&mut places).unwrap();
        assert_eq!((places.of(OsStr::new("a")), disk.path("a").exists()), (Some((2, 2)), true));
        history.undo(&mut places).unwrap();
        history.undo(&mut places).unwrap();
        assert_eq!((places.of(OsStr::new("a")), history.can_undo(), history.can_redo()), (None, false, true));
        for _ in 0..3 {
            history.redo(&mut places).unwrap();
        }
        assert_eq!((places.of(OsStr::new("b")), history.can_redo()), (Some((2, 2)), false));
        history.undo(&mut places).unwrap();
        history.act(place((0, 0)), &mut places).unwrap();
        assert!(!history.can_redo(), "something new was done since");
        assert!(history.undo(&mut places).is_ok() && history.undo(&mut Places::default()).is_ok());
    }

    #[test]
    fn what_cannot_be_taken_back_yet_can_be_tried_again() {
        let disk = Disk::new("again");
        let (mut places, mut history) = (Places::default(), History::default());
        fs::write(disk.path("a"), "mine").unwrap();
        let rename = |to: &str| Deed::Rename { folder: disk.0.clone(), from: "a".into(), to: to.into() };
        history.act(rename("b"), &mut places).unwrap();
        fs::write(disk.path("a"), "other").unwrap();
        let failure = history.undo(&mut places).unwrap_err();
        assert_eq!((failure.error.kind(), failure.name.to_str()), (ErrorKind::AlreadyExists, Some("a")));
        assert_eq!(fs::read_to_string(disk.path("a")).unwrap(), "other");
        assert!(history.can_undo() && !history.can_redo());
        fs::rename(disk.path("a"), disk.path("c")).unwrap();
        history.undo(&mut places).unwrap();
        assert_eq!(fs::read_to_string(disk.path("a")).unwrap(), "mine");
        // Nothing was done, so there is nothing to take back.
        assert!(history.act(rename("c"), &mut places).is_err() && !history.can_undo());
    }

    #[test]
    fn one_that_fails_does_not_stop_the_others() {
        let gone = perform(Deed::Trash(vec!["/none/a".into(), "/none/b".into()]), &mut Places::default());
        let (rest, failure) = gone.failed.unwrap();
        assert_eq!((gone.opposite, failure.name.to_str()), (None, Some("a")));
        assert_eq!(rest, Deed::Trash(vec!["/none/a".into(), "/none/b".into()]));
    }
}
