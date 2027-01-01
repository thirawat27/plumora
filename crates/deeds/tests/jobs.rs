//! Copying and moving as somebody wants it.

mod support;

use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use plumora_deeds::{Answer, Choice, Control, Job, Kind, Partner, Report, Step, run};
use support::{Disk, Told, assert_tidy, fill, look};

fn go(kind: Kind, from: &[PathBuf], into: &Path, partner: &mut dyn Partner) -> Report {
    run(&Job::into_folder(kind, from, into), None, partner, &Control::default())
}

#[test]
fn a_tree_is_copied_with_all_that_belongs_to_it() {
    let disk = Disk::new("copy");
    fill(&disk.path("from/tree"));
    fs::create_dir(disk.path("to")).unwrap();
    let mut told = Told::default();
    let report = go(Kind::Copy, &[disk.path("from/tree")], &disk.path("to"), &mut told);
    assert!(report.is_whole(), "{report:?}");
    assert_eq!(look(&disk.path("from")), look(&disk.path("to")));
    assert_eq!(report.made, [disk.path("to/tree")]);
    let number = |name: &str| fs::metadata(disk.path(name)).unwrap().ino();
    assert_eq!(number("to/tree/a.txt"), number("to/tree/inner/same"), "it is one file with two names");
    assert_ne!(number("to/tree/a.txt"), number("from/tree/a.txt"));
}

#[test]
fn a_file_has_its_name_only_when_it_is_on_the_disk() {
    let disk = Disk::new("order");
    fill(&disk.path("from/tree"));
    fs::create_dir(disk.path("to")).unwrap();
    let mut told = Told::far();
    let report = go(Kind::Move, &[disk.path("from/tree")], &disk.path("to"), &mut told);
    assert!(report.is_whole(), "{report:?}");
    let steps: Vec<Step> = told.steps.iter().map(|(step, _)| *step).collect();
    let first = |wanted: Step| steps.iter().position(|step| *step == wanted).unwrap();
    let last = |wanted: Step| steps.iter().rposition(|step| *step == wanted).unwrap();
    for step in [Step::Write, Step::Sync, Step::Check, Step::Name, Step::SyncFolder] {
        assert!(last(step) < first(Step::Take), "{step:?} comes before any original goes");
    }
    for (at, step) in steps.iter().enumerate().filter(|(_, step)| **step == Step::Sync) {
        assert_eq!(steps[at - 1], Step::Dress, "{step:?}");
    }
    assert!(!disk.path("from/tree").exists());
}

#[test]
fn a_move_keeps_everything_on_the_same_disk_and_on_another() {
    for is_far in [false, true] {
        let disk = Disk::new(&format!("move-{is_far}"));
        fill(&disk.path("from/tree"));
        let single = disk.write("from/single", "one");
        fs::create_dir(disk.path("to")).unwrap();
        let before = look(&disk.path("from"));
        let mut told = if is_far { Told::far() } else { Told::default() };
        let report = go(Kind::Move, &[disk.path("from/tree"), single], &disk.path("to"), &mut told);
        assert!(report.is_whole(), "{report:?}");
        assert_eq!(look(&disk.path("to")), before);
        assert!(look(&disk.path("from")).is_empty());
        assert_eq!(report.moved.len(), 2);
    }
}

#[test]
fn nothing_goes_into_itself_or_over_what_it_lies_in() {
    let disk = Disk::new("itself");
    disk.write("a/b/file", "x");
    symlink(disk.path("a/b"), disk.path("way")).unwrap();
    for kind in [Kind::Copy, Kind::Move] {
        for into in ["a", "a/b", "way"] {
            let mut told = Told::answers(Answer::Replace);
            let report = go(kind, &[disk.path("a")], &disk.path(into), &mut told);
            assert_eq!(report.failed[0].1.kind(), ErrorKind::InvalidInput, "{into}");
        }
    }
    // The inner one would take the place of the folder around it.
    disk.write("x/x/file", "inner");
    let report = go(Kind::Move, &[disk.path("x/x")], &disk.0, &mut Told::answers(Answer::KeepBoth));
    assert_eq!(report.moved[0].1, disk.path("x 2"));
    disk.write("y/y", "inner");
    let report = go(Kind::Move, &[disk.path("y/y")], &disk.0, &mut Told::answers(Answer::Replace));
    assert_eq!(report.failed[0].1.kind(), ErrorKind::InvalidInput);
    assert_eq!(fs::read_to_string(disk.path("y/y")).unwrap(), "inner");
    assert_eq!(fs::read_to_string(disk.path("a/b/file")).unwrap(), "x");
}

#[test]
fn a_copy_beside_the_original_gets_another_name() {
    let disk = Disk::new("beside");
    let file = disk.write("a.txt", "x");
    let mut told = Told::default();
    let report = go(Kind::Copy, std::slice::from_ref(&file), &disk.0, &mut told);
    assert_eq!((report.made, told.asked), (vec![disk.path("a 2.txt")], 0));
    let report = go(Kind::Move, &[file], &disk.0, &mut told);
    assert!(report.moved.is_empty() && report.is_whole());
}

#[test]
fn what_is_there_stays_unless_somebody_says_otherwise() {
    for (kind, is_far) in [(Kind::Copy, false), (Kind::Move, false), (Kind::Move, true)] {
        let disk = Disk::new(&format!("conflicts-{kind:?}-{is_far}"));
        let set = || {
            for name in ["from", "to"] {
                _ = fs::remove_dir_all(disk.path(name));
                disk.write(&format!("{name}/one.txt"), name);
                disk.write(&format!("{name}/tree/inner"), name);
                disk.write(&format!("{name}/tree/only-{name}"), name);
            }
        };
        let text = |name: &str| fs::read_to_string(disk.path(name)).unwrap_or_default();
        let told = |answer| Told { answer, ..if is_far { Told::far() } else { Told::default() } };
        let from = ["one.txt", "tree"].map(|name| disk.path("from").join(name));

        set();
        let report = go(kind, &from, &disk.path("to"), &mut told(Answer::Skip));
        assert_eq!((report.skipped.len(), text("to/one.txt"), text("from/one.txt")), (2, "to".into(), "from".into()));

        set();
        let report = go(kind, &from, &disk.path("to"), &mut told(Answer::KeepBoth));
        assert!(report.is_whole());
        assert_eq!(
            (text("to/one.txt"), text("to/one 2.txt"), text("to/tree 2/inner")),
            ("to".into(), "from".into(), "from".into())
        );

        set();
        let mut partner = told(Answer::Replace);
        let report = go(kind, &from, &disk.path("to"), &mut partner);
        assert!(report.is_whole(), "{report:?}");
        assert_eq!((text("to/one.txt"), text("to/tree/inner"), partner.asked), ("from".into(), "from".into(), 3));
        // Two folders became one.
        assert_eq!((text("to/tree/only-to"), text("to/tree/only-from")), ("to".into(), "from".into()));
        assert_eq!(disk.path("from/tree").exists(), kind == Kind::Copy);
        assert_eq!(report.replaced.len(), 2);
        report.replaced.iter().for_each(|old| fs::remove_file(&old.from).unwrap());
        report.replaced.iter().for_each(|old| plumora_files::restore(old).unwrap());
        assert_eq!((text("to/one.txt"), text("to/tree/inner")), ("to".into(), "to".into()));
        assert_tidy(&disk.0);
    }
}

#[test]
fn what_was_answered_for_all_is_not_asked_again() {
    let disk = Disk::new("for-all");
    let from: Vec<PathBuf> = (0..5).map(|number| disk.write(&format!("from/{number}"), "new")).collect();
    (0..5).for_each(|number| _ = disk.write(&format!("to/{number}"), "old"));
    let mut told = Told { for_all: true, ..Told::answers(Answer::Skip) };
    let report = go(Kind::Copy, &from, &disk.path("to"), &mut told);
    assert_eq!((told.asked, report.skipped.len()), (1, 5));
}

#[test]
fn a_file_that_changes_is_read_again_and_never_lost() {
    for kind in [Kind::Copy, Kind::Move] {
        for always in [false, true] {
            let disk = Disk::new(&format!("changes-{kind:?}-{always}"));
            let file = disk.write("from/file", "old");
            fs::create_dir(disk.path("to")).unwrap();
            let (mut count, other) = (0, file.clone());
            let before = move |_: usize, step: Step, _: &Path| {
                if step == Step::Write && (always || count == 0) {
                    count += 1;
                    fs::write(&other, "new".repeat(count)).unwrap();
                }
                support::far(step)
            };
            let mut told = Told { before: Box::new(before), ..Told::default() };
            let report = go(kind, std::slice::from_ref(&file), &disk.path("to"), &mut told);
            let text = |path: &Path| fs::read_to_string(path).unwrap_or_default();
            match (kind, always) {
                (_, false) => assert_eq!((text(&disk.path("to/file")).as_str(), report.is_whole()), ("new", true)),
                (Kind::Copy, true) => assert_eq!((report.restless.len(), report.is_whole()), (1, true)),
                (Kind::Move, true) => {
                    assert!(!report.is_whole() && !disk.path("to/file").exists());
                    assert!(text(&file).starts_with("newnew"));
                }
            }
            assert_tidy(&disk.0);
        }
    }
}

#[test]
fn what_changed_after_it_was_copied_stays() {
    let disk = Disk::new("late");
    disk.write("from/tree/a", "a");
    disk.write("from/tree/b", "b");
    fs::create_dir(disk.path("to")).unwrap();
    let tree = disk.path("from/tree");
    let before = move |_: usize, step: Step, path: &Path| {
        if step == Step::Take && path.ends_with("a") {
            fs::write(tree.join("b"), "changed").unwrap();
            fs::write(tree.join("new"), "came later").unwrap();
        }
        support::far(step)
    };
    let mut told = Told { before: Box::new(before), ..Told::default() };
    let report = go(Kind::Move, &[disk.path("from/tree")], &disk.path("to"), &mut told);
    assert_eq!(report.failed.len(), 1, "{report:?}");
    assert_eq!(fs::read_to_string(disk.path("from/tree/b")).unwrap(), "changed");
    assert_eq!(fs::read_to_string(disk.path("from/tree/new")).unwrap(), "came later");
    assert!(!disk.path("from/tree/a").exists() && disk.path("to/tree/b").exists());
}

#[test]
fn a_stopped_job_loses_nothing() {
    let disk = Disk::new("stop");
    fill(&disk.path("from/tree"));
    fs::create_dir(disk.path("to")).unwrap();
    let before = look(&disk.path("from"));
    let control = Control::default();
    let stops = control.clone();
    let mut told = Told {
        before: Box::new(move |_, step, path| {
            if step == Step::Write && path.ends_with("large") {
                stops.stop();
            }
            support::far(step)
        }),
        ..Told::default()
    };
    let job = Job::into_folder(Kind::Move, &[disk.path("from/tree")], &disk.path("to"));
    let report = run(&job, None, &mut told, &control);
    assert!(report.is_stopped && told.troubles.is_empty());
    assert_eq!(look(&disk.path("from")), before);
    assert_tidy(&disk.0);
}

#[test]
fn programs_of_others_do_not_become_mine() {
    let disk = Disk::new("rights");
    let file = disk.write("from/file", "x");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o4755)).unwrap();
    fs::create_dir(disk.path("to")).unwrap();
    go(Kind::Copy, &[file], &disk.path("to"), &mut Told::default());
    assert_eq!(fs::metadata(disk.path("to/file")).unwrap().mode() & 0o7777, 0o755);
}

#[test]
fn everything_wrong_can_be_left_out_at_once() {
    let disk = Disk::new("skips");
    let from: Vec<PathBuf> = (0..4).map(|number| disk.path(&format!("none {number}"))).collect();
    let mut told = Told { choice: Choice::SkipAll, ..Told::default() };
    let report = go(Kind::Copy, &from, &disk.0, &mut told);
    assert_eq!((told.troubles.len(), report.failed.len()), (1, 4));
}
