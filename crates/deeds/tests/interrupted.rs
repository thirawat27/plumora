//! Nothing is ever lost: the program is killed at every step, every step goes wrong, and the disk becomes full. This
//! program starts itself again for that, and the other one is killed.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use plumora_deeds::{Answer, Choice, Control, Job, Journal, Kind, Report, Step, left, resume, run};
use rustix::io::Errno;
use rustix::process::{Signal, getpid, kill_process};
use support::{Disk, Told, assert_tidy, far, fill, look, set_times};

const FOLDER: &str = "PLUMORA_DEEDS_FOLDER";
const WORK: &str = "PLUMORA_DEEDS_WORK";

/// How it is done: what, whether as if to another disk, and whether something is there already.
#[derive(Clone, Copy, Debug)]
struct Way {
    kind: Kind,
    is_far: bool,
    answer: Option<Answer>,
}

const WAYS: [Way; 7] = [
    Way { kind: Kind::Copy, is_far: false, answer: None },
    Way { kind: Kind::Copy, is_far: false, answer: Some(Answer::Replace) },
    Way { kind: Kind::Copy, is_far: false, answer: Some(Answer::KeepBoth) },
    Way { kind: Kind::Move, is_far: false, answer: None },
    Way { kind: Kind::Move, is_far: false, answer: Some(Answer::Replace) },
    Way { kind: Kind::Move, is_far: true, answer: None },
    Way { kind: Kind::Move, is_far: true, answer: Some(Answer::Replace) },
];

fn begin(top: &Path, way: Way) {
    // What was there before goes without its rights.
    plumora_deeds::remove(top, &Control::default(), &mut |_| {});
    fs::create_dir_all(top.join("to")).unwrap();
    fill(&top.join("from/tree"));
    fs::write(top.join("from/single"), "one alone").unwrap();
    set_times(&top.join("from"), 1_000_000_000);
    if way.answer.is_some() {
        fs::create_dir_all(top.join("to/tree/inner")).unwrap();
        for name in ["single", "tree/a.txt", "tree/inner/large", "tree/old"] {
            fs::write(top.join("to").join(name), format!("old {name}")).unwrap();
        }
        set_times(&top.join("to"), 900_000_000);
    }
}

fn job(top: &Path, way: Way) -> Job {
    Job::into_folder(way.kind, &["tree", "single"].map(|name| top.join("from").join(name)), &top.join("to"))
}

fn partner(way: Way, mut before: impl FnMut(usize, Step) -> io::Result<()> + 'static) -> Told {
    let steps = move |number, step, _: &Path| {
        before(number, step)?;
        if way.is_far { far(step) } else { Ok(()) }
    };
    Told { before: Box::new(steps), for_all: true, ..Told::answers(way.answer.unwrap_or(Answer::Stop)) }
}

fn work(top: &Path, way: Way, partner: &mut Told) -> Report {
    let job = job(top, way);
    let journal = Journal::begin(&top.join("journals"), &job).unwrap();
    run(&job, Some(journal), partner, &Control::default())
}

/// The other program: it does the job, and is killed by itself before one of its steps.
#[test]
fn the_other_one_works() {
    let (Some(folder), Ok(work_of)) = (std::env::var_os(FOLDER).map(PathBuf::from), std::env::var(WORK)) else {
        return;
    };
    let numbers: Vec<usize> = work_of.split(' ').map(|it| it.parse().unwrap()).collect();
    let way = WAYS[numbers[1]];
    match numbers[0] {
        0 => {
            let before = move |number, _| {
                if number == numbers[2] {
                    kill_process(getpid(), Signal::KILL).unwrap();
                }
                Ok(())
            };
            work(&folder, way, &mut partner(way, before));
        }
        1 => faults(&folder, way),
        2 => full_disk(&folder),
        // Goes on with what is there, or begins, until somebody else kills it.
        _ => {
            let slowly = |_, _| {
                std::thread::sleep(Duration::from_micros(300));
                Ok(())
            };
            match left(&folder.join("journals")).pop() {
                Some(left) => _ = resume(left, &mut partner(way, slowly), &Control::default()),
                None if !folder.join("begun").exists() => {
                    fs::write(folder.join("begun"), "").unwrap();
                    work(&folder, way, &mut partner(way, slowly));
                }
                None => {}
            }
        }
    }
}

fn other(top: &Path, what: [usize; 3], with: &[&str]) -> Command {
    let own = std::env::current_exe().unwrap();
    let mut words = with.iter().map(Into::into).collect::<Vec<std::ffi::OsString>>();
    words.extend([own.into(), "--exact".into(), "the_other_one_works".into(), "--nocapture".into()]);
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]).env(FOLDER, top).env(WORK, what.map(|it| it.to_string()).join(" "));
    // Its trash is its own.
    command.env("XDG_DATA_HOME", top.join("data")).stdout(Stdio::null());
    command
}

fn whole(top: &Path) -> BTreeMap<PathBuf, String> {
    let mut all = look(top);
    // What a folder may do is not decided until its end.
    all.retain(|_, what| !what.starts_with("folder"));
    all
}

/// Each original is whole where it was or at its goal, and what was there before is there or in the trash.
fn assert_kept(top: &Path, originals: &BTreeMap<PathBuf, String>, old: &BTreeMap<PathBuf, String>, way: Way, at: &str) {
    let (from, to) = (whole(&top.join("from")), whole(&top.join("to")));
    for (path, is) in originals {
        let is_kept = from.get(path) == Some(is) || way.kind == Kind::Move && to.get(path) == Some(is);
        assert!(is_kept, "{at}: {path:?} is lost: {:?} {:?}", from.get(path), to.get(path));
    }
    let trash = fs::exists(top.join("data/Trash/files")).unwrap().then(|| whole(&top.join("data/Trash/files")));
    for (path, is) in old {
        let in_trash = trash.iter().flatten().any(|(_, trashed)| trashed == is);
        assert!(to.get(path) == Some(is) || in_trash, "{at}: {path:?} was there before and is lost");
    }
    // Nothing that has a name of its own is half there.
    for (path, is) in to.iter().filter(|(path, _)| !path.to_string_lossy().contains(".plumora-")) {
        // With both kept, the new ones have other names.
        let known = originals.values().chain(old.values()).any(|known| known == is);
        assert!(known, "{at}: {path:?} is neither the one nor the other: {is}");
    }
}

fn end_of(status: ExitStatus, at: &str) -> bool {
    use std::os::unix::process::ExitStatusExt;
    assert!(status.success() || status.signal() == Some(9), "{at}: {status}");
    status.success()
}

#[test]
fn a_kill_at_any_step_loses_nothing_and_the_rest_is_done_later() {
    for (number, way) in WAYS.into_iter().enumerate() {
        let disk = Disk::fast(&format!("killed-{number}"));
        let top = &disk.0;
        begin(top, way);
        let (originals, old) = (whole(&top.join("from")), whole(&top.join("to")));
        other(top, [0, number, usize::MAX], &[]).status().unwrap();
        let wanted = look(&top.join("to"));
        assert!(wanted.len() > 10);
        let mut step = 0;
        loop {
            begin(top, way);
            let at = format!("{way:?} at step {step}");
            let is_done = end_of(other(top, [0, number, step], &[]).status().unwrap(), &at);
            assert_kept(top, &originals, &old, way, &at);
            if is_done {
                break;
            }
            // Killed once more on the way, soon after it went on.
            assert!(end_of(other(top, [3, number, 0], &[]).status().unwrap(), &at));
            assert_kept(top, &originals, &old, way, &at);
            assert_tidy(&top.join("to"));
            assert_eq!(fs::read_dir(top.join("journals")).map_or(0, Iterator::count), 0, "{at}");
            // With both kept there can be one more of them, but never one less.
            let is = look(&top.join("to"));
            if way.answer != Some(Answer::KeepBoth) {
                assert_eq!(is, wanted, "{at}");
            }
            assert!(wanted.iter().all(|(path, what)| is.get(path) == Some(what)), "{at}: {is:?}");
            assert_eq!(
                whole(&top.join("from")).len(),
                if way.kind == Kind::Move { 0 } else { originals.len() },
                "{at}"
            );
            step += 1;
        }
        assert!(step > 30 || !way.is_far, "{way:?} has only {step} steps");
    }
}

#[test]
fn a_kill_from_outside_at_any_time_loses_nothing() {
    for (number, way) in WAYS.into_iter().enumerate().filter(|(_, way)| way.answer != Some(Answer::KeepBoth)) {
        let disk = Disk::new(&format!("shot-{number}"));
        let top = &disk.0;
        begin(top, way);
        let (originals, old) = (whole(&top.join("from")), whole(&top.join("to")));
        let mut kills = 0;
        loop {
            let mut child = other(top, [3, number, 0], &[]).spawn().unwrap();
            std::thread::sleep(Duration::from_millis(8 + kills * 7 % 40 + kills / 10));
            _ = child.kill();
            let is_done = end_of(child.wait().unwrap(), "shot");
            assert_kept(top, &originals, &old, way, &format!("{way:?} after {kills} kills"));
            if is_done && left(&top.join("journals")).is_empty() {
                break;
            }
            kills += 1;
            assert!(kills < 2000, "it never ends");
        }
        assert_tidy(&top.join("to"));
        assert!(originals.iter().all(|(path, is)| look(&top.join("to")).get(path) == Some(is)), "{way:?}");
    }
}

#[test]
fn whatever_goes_wrong_loses_nothing() {
    for number in 0..WAYS.len() {
        let disk = Disk::fast(&format!("faults-{number}"));
        let done = other(&disk.0, [1, number, 0], &[]).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
    }
}

/// In the other program, which has a trash of its own.
fn faults(folder: &Path, way: Way) {
    let top = &folder.join("work");
    let set = || {
        begin(top, way);
        plumora_deeds::remove(&folder.join("data"), &Control::default(), &mut |_| {});
        // The look at what is kept finds the trash there.
        fs::create_dir_all(folder.join("data")).unwrap();
        std::os::unix::fs::symlink(folder.join("data"), top.join("data")).unwrap();
    };
    set();
    let (originals, old) = (whole(&top.join("from")), whole(&top.join("to")));
    let mut told = partner(way, |_, _| Ok(()));
    assert!(work(top, way, &mut told).is_whole());
    let (count, wanted) = (told.steps.len(), look(&top.join("to")));
    for step in 0..count {
        for (error, choices) in
            [(Errno::NOSPC, [Choice::Skip, Choice::Again]), (Errno::IO, [Choice::SkipAll, Choice::Stop])]
        {
            for choice in choices {
                set();
                let at = format!("{way:?}, step {step}, {error}, {choice:?}");
                let fails = move |number, _| if number == step { Err(error.into()) } else { Ok(()) };
                let mut told = Told { choice, ..partner(way, fails) };
                let report = work(top, way, &mut told);
                assert_kept(top, &originals, &old, way, &at);
                assert_tidy(&top.join("to"));
                assert_eq!(fs::read_dir(top.join("journals")).unwrap().count(), 0, "{at}");
                // Without its journal it goes on, and a folder that could not go is no loss.
                let is_quiet = matches!(told.steps[step].0, Step::Note | Step::Take);
                assert!(is_quiet || !told.troubles.is_empty() || report.is_whole(), "{at}");
                if choice == Choice::Again && !is_quiet {
                    assert!(report.is_whole(), "{at}: {report:?}");
                    assert_eq!(look(&top.join("to")), wanted, "{at}");
                }
            }
        }
    }
}

#[test]
fn a_full_disk_loses_nothing() {
    let disk = Disk::new("full");
    fs::create_dir(disk.path("small")).unwrap();
    // A disk of its own, which only the other program sees.
    let with = ["unshare", "--user", "--map-root-user", "--mount", "sh", "-c"];
    let can = Command::new(with[0]).args(&with[1..4]).arg("true").output().is_ok_and(|done| done.status.success());
    if !can {
        // Said aloud, because nothing was proven.
        println!("no small disk can be made here, so a full one was not tried");
        return;
    }
    let small = disk.path("small");
    let script = format!("mount -t tmpfs -o size=2m small '{}' && exec \"$0\" \"$@\"", small.display());
    let done = other(&disk.0, [2, 0, 0], &[&with[..], &[script.as_str()]].concat()).output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
}

fn full_disk(top: &Path) {
    let small = top.join("small");
    for kind in [Kind::Copy, Kind::Move] {
        let from = Disk::at(top.join("from"));
        let names = ["a", "b", "c", "d"];
        let files: Vec<PathBuf> = names.iter().map(|name| from.write(name, name.repeat(900_000))).collect();
        let before = look(&from.0);
        // It is told before it begins, and tries nevertheless. Two of them have room.
        let report = {
            let mut told = Told::default();
            let report = run(&Job::into_folder(kind, &files, &small), None, &mut told, &Control::default());
            assert_eq!(told.troubles[0], (small.clone(), ErrorKind::StorageFull));
            report
        };
        assert_eq!(report.failed.len(), 2, "{report:?}");
        assert!(report.failed.iter().all(|(_, error)| error.kind() == ErrorKind::StorageFull));
        let (is, there) = (look(&from.0), look(&small));
        assert_eq!(there.len(), 2);
        for (path, what) in &before {
            assert!(is.get(path) == Some(what) || kind == Kind::Move && there.get(path) == Some(what), "{path:?}");
        }
        assert_eq!(is.len(), if kind == Kind::Move { 2 } else { 4 });
        for name in there.keys() {
            fs::remove_file(small.join(name)).unwrap();
        }
    }
}
