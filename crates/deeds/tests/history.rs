//! Everything that was done can be taken back, and done again. All of it is in one test program of its own, which has a
//! trash of its own.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use plumora_deeds::{Answer, Control, Deed, History, Job, Kind, Undone};
use support::{Disk, Told, far, fill, look};

type State = BTreeMap<PathBuf, String>;

const FOLDER: &str = "PLUMORA_DEEDS_FOLDER";

fn act(history: &mut History, deed: Deed, partner: &mut Told) {
    let done = deed.perform(None, partner, &Control::default());
    assert!(done.failed.is_empty(), "{done:?}");
    history.add(done.opposite);
}

fn back(history: &mut History, is_undo: bool, partner: &mut Told) -> Undone {
    let deed = if is_undo { history.undo() } else { history.redo() }.unwrap();
    let mut done = deed.perform(None, partner, &Control::default());
    history.undone(is_undo, &mut done);
    done
}

#[test]
fn everything_can_be_taken_back() {
    let disk = Disk::new("history");
    let own = std::env::current_exe().unwrap();
    let mut other = Command::new(own);
    other
        .args(["--exact", "the_other_one_tries", "--nocapture"])
        .env(FOLDER, disk.path("work"))
        .env("XDG_DATA_HOME", disk.path("data"));
    let done = other.output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
}

#[test]
fn the_other_one_tries() {
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else { return };
    for is_far in [false, true] {
        let partner = || Told {
            before: Box::new(move |_, step, _| if is_far { far(step) } else { Ok(()) }),
            ..Told::answers(Answer::Replace)
        };
        round(&Disk::at(folder.clone()), &partner);
    }
}

fn round(disk: &Disk, partner: &dyn Fn() -> Told) {
    fill(&disk.path("from/tree"));
    for name in ["from/one", "to/one", "to/tree/a.txt", "to/tree/only", "names/a", "names/b"] {
        disk.write(name, name);
    }
    let files = ["from/one", "from/tree"].map(|name| disk.path(name));
    let job = |kind| Deed::Do(Job::into_folder(kind, &files, &disk.path("to")));
    let names = |all: &[(&str, &str)]| {
        let all = all.iter().map(|(from, to)| (from.into(), to.into())).collect();
        Deed::Names { folder: disk.path("names"), all }
    };
    let deeds = [job(Kind::Copy), names(&[("a", "b"), ("b", "a")]), Deed::Trash(files.to_vec())];
    let mut history = History::default();
    let mut states = vec![look(&disk.0)];
    let one = |deed: Deed, states: &mut Vec<_>, history: &mut History| {
        act(history, deed, &mut partner());
        states.push(look(&disk.0));
    };
    deeds.into_iter().for_each(|deed| one(deed, &mut states, &mut history));
    for _ in 0..2 {
        go(disk, &mut history, &states, partner);
    }
    // From the beginning on, with a move.
    while history.can_undo() {
        back(&mut history, true, &mut partner());
    }
    states.truncate(1);
    one(job(Kind::Move), &mut states, &mut history);
    assert!(!disk.path("from/one").exists() && !history.can_redo());
    for _ in 0..2 {
        go(disk, &mut history, &states, partner);
    }
    // Something else is there by now. It stays, and after it has gone it goes on.
    fs::write(disk.path("from/one"), "something else").unwrap();
    let mut told = Told { answer: Answer::Skip, ..partner() };
    back(&mut history, true, &mut told);
    assert_eq!(fs::read_to_string(disk.path("from/one")).unwrap(), "something else");
}

/// All the way back, and forth again.
fn go(disk: &Disk, history: &mut History, states: &[State], partner: &dyn Fn() -> Told) {
    for state in states.iter().rev().skip(1) {
        let done = back(history, true, &mut partner());
        assert!(done.failed.is_empty(), "{done:?}");
        assert_same(&look(&disk.0), state);
    }
    assert!(!history.can_undo());
    for state in &states[1..] {
        let done = back(history, false, &mut partner());
        assert!(done.failed.is_empty(), "{done:?}");
        assert_same(&look(&disk.0), state);
    }
    assert!(!history.can_redo());
}

/// The folder whose files came into another one goes when it is empty, but not when that is done once more.
fn assert_same(is: &State, wanted: &State) {
    let without = |state: &State| state.clone().into_iter().filter(|(path, _)| !path.ends_with("from/tree")).collect();
    let (is, wanted): (State, State) = (without(is), without(wanted));
    assert_eq!(is, wanted);
}
