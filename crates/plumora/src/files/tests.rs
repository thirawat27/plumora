use super::*;
use std::fs::{Permissions, create_dir, create_dir_all, read, read_link, set_permissions, write};
use std::os::unix::fs::{FileExt, PermissionsExt, symlink};

const DATE: &str = "2026-12-28T10:00:00";

/// A folder that goes with the test.
struct Room(PathBuf);

impl Room {
    fn new(name: &str) -> Self {
        Self::in_folder(&std::env::temp_dir(), name)
    }

    fn in_folder(folder: &Path, name: &str) -> Self {
        let place = folder.join(format!("plumora-files-{name}-{}", std::process::id()));
        create_dir_all(&place).unwrap();
        Self(place)
    }

    /// Another disk, if this computer has one for everybody.
    fn elsewhere(name: &str) -> Option<Self> {
        let is_other = |folder: &&Path| {
            folder.metadata().is_ok_and(|data| data.dev() != std::env::temp_dir().metadata().unwrap().dev())
        };
        let found = [Path::new("/dev/shm"), Path::new("/var/tmp")].into_iter().find(is_other);
        if found.is_none() {
            eprintln!("no other disk here");
        }
        found.map(|folder| Self::in_folder(folder, name))
    }

    fn make(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        create_dir_all(path.parent().unwrap()).unwrap();
        write(&path, text).unwrap();
        path
    }

    /// Everything in it, also what is hidden.
    fn names(&self, folder: &str) -> Vec<String> {
        let entries = self.0.join(folder).read_dir().unwrap().flatten();
        let mut names: Vec<String> =
            entries.map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    fn text(&self, name: &str) -> String {
        String::from_utf8(read(self.0.join(name)).unwrap()).unwrap()
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        copy::remove_own(&self.0);
    }
}

fn job(way: Way, sources: &[&Path], folder: &Path, clash: Clash) -> Job {
    let sources = sources.iter().map(|path| path.to_path_buf()).collect();
    Job { way, sources, folder: folder.to_path_buf(), clash, date: DATE.to_string() }
}

fn do_it(way: Way, sources: &[&Path], folder: &Path) -> Outcome {
    run(&job(way, sources, folder, Clash::Both), &Progress::default())
}

fn is_root() -> bool {
    rustix::process::getuid().is_root()
}

#[test]
fn names_get_numbers() {
    let next = |name: &str, is_folder: bool| next_name(OsStr::new(name), is_folder).into_string().unwrap();
    assert_eq!(next("a.txt", false), "a (2).txt");
    assert_eq!(next("a (2).txt", false), "a (3).txt");
    assert_eq!(next("a (1).txt", false), "a (1) (2).txt");
    assert_eq!(next("a (9).tar.gz", false), "a (10).tar.gz");
    assert_eq!(next("version 1.2", true), "version 1.2 (2)");
    assert_eq!(next(".bashrc", false), ".bashrc (2)");
    assert_eq!(next("Dr. Who comes", false), "Dr. Who comes (2)");
    assert_eq!(next("(2).txt", false), "(2) (2).txt");
    assert_eq!(next("a (4294967295)", false), "a (4294967295) (2)");
    // Every letter here has three bytes, and none is cut in two.
    let long = format!("{}.txt", "ก".repeat(83));
    let name = next(&long, false);
    assert!(name.len() <= LONGEST && name.ends_with("ก (2).txt"), "{}", name.len());
    let odd = next_name(&OsString::from_vec([&[0xFF; 250][..], b".text"].concat()), false);
    assert_eq!(odd.len(), LONGEST);
}

#[test]
fn some_names_are_none() {
    for bad in ["", ".", "..", "a/b", "a\0b"] {
        assert!(!is_name(OsStr::new(bad)), "{bad:?}");
    }
    assert!(!is_name(OsStr::new(&"a".repeat(256))) && is_name(OsStr::new(&"a".repeat(255))));
    assert!(is_name(OsStr::new("two\nlines")) && is_name(OsStr::new("...")));
}

#[test]
fn a_folder_is_copied_as_it_is() {
    let room = Room::new("copy");
    room.make("from/a.txt", "one");
    room.make("from/deep/er/b", "two");
    let odd = room.0.join("from").join(OsStr::from_bytes(b"odd\xFF\nname"));
    write(&odd, "three").unwrap();
    symlink("/etc/passwd", room.0.join("from/link")).unwrap();
    symlink("nowhere", room.0.join("from/broken")).unwrap();
    let script = room.make("from/run", "#!/bin/sh\n");
    set_permissions(&script, Permissions::from_mode(0o755)).unwrap();
    set_permissions(room.0.join("from/deep"), Permissions::from_mode(0o555)).unwrap();
    create_dir(room.0.join("to")).unwrap();

    let progress = Progress::default();
    let done = run(&job(Way::Copy, &[&room.0.join("from")], &room.0.join("to"), Clash::Both), &progress);
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!(progress.share(), 100);
    assert_eq!(room.names("to"), ["from"]);
    assert_eq!(room.names("to/from"), room.names("from"));
    assert_eq!((room.text("to/from/a.txt"), room.text("to/from/deep/er/b")), ("one".into(), "two".into()));
    assert_eq!(read_link(room.0.join("to/from/link")).unwrap(), Path::new("/etc/passwd"));
    let mode = |name: &str| room.0.join(name).metadata().unwrap().mode() & 0o777;
    assert_eq!((mode("to/from/run"), mode("to/from/deep")), (0o755, 0o555));
    let time = |name: &str| room.0.join(name).metadata().unwrap().modified().unwrap();
    assert_eq!(time("to/from/a.txt"), time("from/a.txt"));
}

#[test]
fn large_files_and_holes_are_copied() {
    let room = Room::new("large");
    let bytes: Vec<u8> = (0..9_000_000_u32).map(|number| (number % 251) as u8).collect();
    let path = room.0.join("large");
    write(&path, &bytes).unwrap();
    let hole = std::fs::File::create(room.0.join("hole")).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&hole, b"end", 40_000_000).unwrap();
    hole.set_len(50_000_000).unwrap();
    create_dir(room.0.join("to")).unwrap();
    let done = do_it(Way::Copy, &[&path, &room.0.join("hole")], &room.0.join("to"));
    assert!(done.failures.is_empty());
    assert!(read(room.0.join("to/large")).unwrap() == bytes);
    assert!(read(room.0.join("to/hole")).unwrap() == read(room.0.join("hole")).unwrap());
}

#[test]
fn nothing_is_written_over() {
    let room = Room::new("clash");
    let (one, two) = (room.make("a/x.txt", "new"), room.make("b/x.txt", "other"));
    room.make("to/x.txt", "old");
    let to = room.0.join("to");
    assert_eq!(clashes(&job(Way::Copy, &[&one, &two], &to, Clash::Both)), ["x.txt", "x.txt"]);
    let done = do_it(Way::Move, &[&one, &two], &to);
    assert!(done.failures.is_empty() && !one.exists() && !two.exists());
    let texts = ["to/x.txt", "to/x (2).txt", "to/x (3).txt"].map(|name| room.text(name));
    assert_eq!(texts, ["old", "new", "other"]);

    // Undone, both are where they were.
    assert!(undo(done.steps, DATE).failures.is_empty());
    assert_eq!((room.text("a/x.txt"), room.text("b/x.txt")), ("new".into(), "other".into()));
    assert_eq!(room.names("to"), ["x.txt"]);

    // One that is left out changes nothing.
    let done = run(&job(Way::Move, &[&one], &to, Clash::Skip), &Progress::default());
    assert!(done.steps.is_empty() && done.failures.is_empty() && one.exists());
    // A copy beside itself gets a number without a question.
    assert!(clashes(&job(Way::Copy, &[&one], &room.0.join("a"), Clash::Both)).is_empty());
    let done = run(&job(Way::Copy, &[&one], &room.0.join("a"), Clash::Replace), &Progress::default());
    assert_eq!(done.steps, [Step::Made(room.0.join("a/x (2).txt"))]);
    // And moved to where it is, it stays.
    assert!(do_it(Way::Move, &[&one], &room.0.join("a")).steps.is_empty() && one.exists());
}

#[test]
fn a_folder_does_not_go_into_itself() {
    let room = Room::new("itself");
    room.make("a/b/c", "text");
    let a = room.0.join("a");
    symlink("a", room.0.join("link")).unwrap();
    for (way, folder) in [(Way::Copy, "a/b"), (Way::Move, "a/b"), (Way::Copy, "a"), (Way::Move, "link/b")] {
        let done = do_it(way, &[&a], &room.0.join(folder));
        assert_eq!(done.failures.len(), 1, "{way:?} {folder}");
        assert_eq!((room.names("a"), room.names("a/b")), (vec!["b".to_string()], vec!["c".to_string()]));
    }
    // What replaces the folder in which it is would go away with it.
    room.make("a/a/inner", "inner");
    let done = run(&job(Way::Move, &[&room.0.join("a/a")], &room.0, Clash::Replace), &Progress::default());
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert_eq!((room.names("a (2)"), room.names("a")), (vec!["inner".to_string()], vec!["b".to_string()]));
}

#[test]
fn what_fails_leaves_everything_as_it_was() {
    let room = Room::new("fails");
    room.make("from/good", "good");
    // A device is nothing that can be copied.
    let device = Path::new("/dev/null");
    create_dir(room.0.join("to")).unwrap();
    let done = do_it(Way::Copy, &[device, &room.0.join("gone"), &room.0.join("from")], &room.0.join("to"));
    let kinds: Vec<ErrorKind> = done.failures.iter().map(|failure| failure.error.kind()).collect();
    assert_eq!(kinds, [ErrorKind::Unsupported, ErrorKind::NotFound]);
    assert_eq!(room.names("to"), ["from"]);

    // Somebody has stopped it.
    let progress = Progress::default();
    progress.stop();
    let done = run(&job(Way::Copy, &[&room.0.join("from")], &room.0.join("to"), Clash::Both), &progress);
    assert!(done.is_stopped && done.failures.is_empty() && room.names("to") == ["from"]);

    if is_root() {
        return eprintln!("nothing is forbidden here");
    }
    let secret = room.make("from/secret", "secret");
    set_permissions(&secret, Permissions::from_mode(0o000)).unwrap();
    let done = do_it(Way::Copy, &[&room.0.join("from")], &room.0.join("to"));
    assert_eq!(done.failures[0].error.kind(), ErrorKind::PermissionDenied);
    assert_eq!(room.names("to"), ["from"]);
}

#[test]
fn another_disk_gets_a_copy_first() {
    let (room, Some(other)) = (Room::new("disk"), Room::elsewhere("disk")) else { return };
    room.make("from/a", "one");
    room.make("from/deep/b", "two");
    symlink("a", room.0.join("from/link")).unwrap();
    let from = room.0.join("from");
    assert!(!is_same_disk(&from, &other.0) && is_same_disk(&from, &room.0));
    let done = do_it(Way::Move, &[&from], &other.0);
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert!(!from.exists());
    assert_eq!((other.text("from/a"), other.text("from/deep/b")), ("one".into(), "two".into()));
    assert!(undo(done.steps, DATE).failures.is_empty());
    assert_eq!(room.names("from"), ["a", "deep", "link"]);
    assert!(other.names("").is_empty());
}

#[test]
fn what_came_during_a_copy_stays() {
    let room = Room::new("meanwhile");
    let (one, two) = (room.make("from/one", "1"), room.make("from/two", "2"));
    let progress = Progress::default();
    let mut copier = Copier::new(&progress);
    copier.copy(&room.0.join("from"), &room.0.join("to")).unwrap();
    write(&one, "longer").unwrap();
    room.make("from/three", "3");
    assert!(copier.remove_sources().is_err());
    assert!(!two.exists());
    assert_eq!(room.names("from"), ["one", "three"]);
}

#[test]
fn what_is_thrown_away_comes_back() {
    let room = Room::new("trash");
    let trash = room.0.join("home/Trash");
    let throw = |path: &Path| trash::put_into(path, DATE, &trash).unwrap();
    let path = room.make("ไฟล์ 1.txt", "first");
    let first = throw(&path);
    let note = room.text("home/Trash/info/ไฟล์ 1.txt.trashinfo");
    assert!(
        note.starts_with("[Trash Info]\nPath=/")
            && note.ends_with("%201.txt\nDeletionDate=2026-12-28T10:00:00\n")
    );
    room.make("ไฟล์ 1.txt", "second");
    let second = throw(&path);
    assert_eq!(room.names("home/Trash/files"), ["ไฟล์ 1.2.txt", "ไฟล์ 1.txt"]);
    // The place is taken again, so that the older one gets a number.
    assert!(undo(vec![first, second], DATE).failures.is_empty());
    assert_eq!((room.text("ไฟล์ 1.txt"), room.text("ไฟล์ 1 (2).txt")), ("second".into(), "first".into()));
    assert!(room.names("home/Trash/info").is_empty());

    // A link goes, and not what it leads to. The longest name finds room for the note.
    let link = room.0.join("b".repeat(255));
    symlink(&path, &link).unwrap();
    let step = throw(&link);
    assert!(path.exists() && link.symlink_metadata().is_err());
    let Step::Trashed { to, note, .. } = &step else { panic!() };
    assert!(to.symlink_metadata().unwrap().is_symlink() && note.exists());
    // Somebody has emptied the trash meanwhile.
    std::fs::remove_file(to).unwrap();
    assert_eq!(undo(vec![step], DATE).failures[0].error.kind(), ErrorKind::NotFound);
}

#[test]
fn a_disk_has_a_trash_of_its_own() {
    let (room, Some(other)) = (Room::new("own-trash"), Room::elsewhere("own-trash")) else { return };
    let path = other.make("file", "text");
    let top = other.0.parent().unwrap();
    let own = format!(".Trash-{}", rustix::process::getuid().as_raw());
    let was_there = top.join(&own).exists();
    let step = trash::put_into(&path, DATE, &room.0.join("Trash")).unwrap();
    let Step::Trashed { to, .. } = &step else { panic!() };
    assert!(to.starts_with(top) && !to.starts_with(&other.0), "{}", to.display());
    assert!(undo(vec![step], DATE).failures.is_empty() && path.exists());
    if !was_there {
        copy::remove_own(&top.join(own));
    }
}

#[test]
fn deleting_follows_no_link() {
    let room = Room::new("delete");
    let kept = room.make("kept/file", "text");
    create_dir(room.0.join("gone")).unwrap();
    symlink(room.0.join("kept"), room.0.join("gone/link")).unwrap();
    symlink(room.0.join("kept"), room.0.join("alone")).unwrap();
    let done = delete(&[room.0.join("gone"), room.0.join("alone"), room.0.join("never")]);
    assert!(done.failures.is_empty() && kept.exists());
    assert_eq!(room.names(""), ["kept"]);
}

#[test]
fn a_name_is_changed_only_into_a_free_one() {
    let room = Room::new("rename");
    let (one, two) = (room.make("one", "1"), room.make("two", "2"));
    assert_eq!(rename(&one, OsStr::new("two")).unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert!(rename(&one, OsStr::new("../out")).is_err());
    let step = rename(&one, OsStr::new("ใหม่")).unwrap();
    assert_eq!((room.text("ใหม่"), room.text("two")), ("1".into(), "2".into()));
    undo(vec![step], DATE);
    assert!(one.exists() && two.exists());
    // Also on a stick, where the new name finds the old one.
    let capital = rename(&one, OsStr::new("ONE")).unwrap();
    assert_eq!(room.names(""), ["ONE", "two"]);
    undo(vec![capital], DATE);
    assert_eq!(room.names(""), ["one", "two"]);
    // Two names of one file are not one name.
    std::fs::hard_link(&one, room.0.join("One")).unwrap();
    assert!(!is_same_file(&one, &room.0.join("One")) && rename(&one, OsStr::new("One")).is_err());
}

#[test]
fn new_ones_find_a_free_name() {
    let room = Room::new("new");
    for name in ["New folder", "New folder (2)"] {
        assert_eq!(make_folder(&room.0, "New folder").unwrap(), room.0.join(name));
    }
    let name = OsStr::new("Letter.txt");
    assert_eq!(make_file(&room.0, name, None).unwrap(), room.0.join("Letter.txt"));
    let template = room.make("templates/Letter.txt", "Dear");
    assert_eq!(make_file(&room.0, name, Some(&template)).unwrap(), room.0.join("Letter (2).txt"));
    assert_eq!(room.text("Letter (2).txt"), "Dear");
    assert!(make_file(&room.0, name, Some(&room.0.join("none"))).is_err());
    assert_eq!(room.names("").len(), 5);
}

#[test]
fn what_another_one_has_begun_is_not_touched() {
    let room = Room::new("begun");
    let path = room.make("a", "new");
    // A desktop with the same number was killed here, or one on another computer copies to this disk.
    let begun: Vec<String> =
        (0..300).map(|number| format!(".plumora-{}-{number}", std::process::id())).collect();
    begun.iter().for_each(|name| _ = room.make(&format!("to/{name}"), "only here"));
    let done = do_it(Way::Copy, &[&path], &room.0.join("to"));
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    assert!(begun.iter().all(|name| room.0.join("to").join(name).exists()));
    assert_eq!(room.text("to/a"), "new");
}

#[test]
fn a_folder_that_is_there_twice_is_not_copied_into_itself() {
    let room = Room::new("twice");
    room.make("a/b", "text");
    // As it is when the folder is mounted a second time, and the copy goes to the other place.
    let progress = Progress::default();
    let done = Copier::new(&progress).copy(&room.0.join("a"), &room.0.join("a/new"));
    assert_eq!(done.unwrap_err().kind(), ErrorKind::InvalidInput);
}

/// Runs a test as a program of its own: a limit holds for the whole program, and with it for the other tests. Whether
/// this is that program.
fn is_with_few_files(name: &str) -> bool {
    if std::env::var_os("PLUMORA_FEW_FILES").is_some() {
        return true;
    }
    let name = format!("files::tests::{name}");
    let mut own = std::process::Command::new(std::env::current_exe().unwrap());
    let done = own.args(["--exact", &name, "--nocapture"]).env("PLUMORA_FEW_FILES", "1").output().unwrap();
    let (said, error) = (String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
    assert!(done.status.success() && said.contains("1 passed"), "{said}{error}");
    false
}

/// Does something for which not one file for each folder can be open. The threads that do it have no more room than
/// others.
fn with_few_files<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    use rustix::process::{Resource::Nofile, Rlimit, getrlimit, setrlimit};
    let files = getrlimit(Nofile);
    setrlimit(Nofile, Rlimit { current: Some(1024), ..files }).unwrap();
    let done = std::thread::spawn(work).join().unwrap();
    setrlimit(Nofile, files).unwrap();
    done
}

/// Almost as deep as a path can be long.
fn deep_folder(room: &Room) -> PathBuf {
    let from = room.0.join("from");
    let end = end_of(from.clone());
    create_dir_all(end.parent().unwrap()).unwrap();
    write(end, "text").unwrap();
    from
}

fn end_of(mut from: PathBuf) -> PathBuf {
    while from.as_os_str().len() < 3900 {
        from.push("d");
    }
    from.join("end")
}

#[test]
fn a_very_deep_folder_is_copied() {
    if !is_with_few_files("a_very_deep_folder_is_copied") {
        return;
    }
    let room = Room::new("deep");
    let from = deep_folder(&room);
    let to = room.0.join("to");
    create_dir(&to).unwrap();
    let source = from.clone();
    let done = with_few_files(move || do_it(Way::Copy, &[&source], &to));
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    let end = room.0.join("to").join(end_of(from).strip_prefix(&room.0).unwrap());
    assert_eq!(read(end).unwrap(), b"text");
}

#[test]
fn rights_for_one_person_are_not_for_the_whole_group() {
    let room = Room::new("rights");
    let path = room.make("a", "secret");
    // The owner reads and writes, the person 4242 reads, the group nothing, and nobody else.
    let mut rights = 2_u32.to_le_bytes().to_vec();
    for (tag, right, person) in [(1_u16, 6_u16, !0_u32), (2, 4, 4242), (4, 0, !0), (16, 4, !0), (32, 0, !0)] {
        rights.extend([&tag.to_le_bytes()[..], &right.to_le_bytes(), &person.to_le_bytes()].concat());
    }
    const NAME: &str = "system.posix_acl_access";
    let flags = rustix::fs::XattrFlags::empty();
    if let Err(error) = rustix::fs::lsetxattr(&path, NAME, &rights, flags) {
        return eprintln!("no such rights here: {error}");
    }
    create_dir(room.0.join("to")).unwrap();
    assert!(do_it(Way::Copy, &[&path], &room.0.join("to")).failures.is_empty());
    let mut there = [0; 256];
    let length = rustix::fs::lgetxattr(room.0.join("to/a"), NAME, &mut there[..]);
    assert_eq!(length.map(|length| &there[..length]), Ok(&rights[..]));
}

#[test]
fn half_a_move_is_undone_without_a_loss() {
    let (room, Some(other)) = (Room::new("half"), Room::elsewhere("half")) else { return };
    if is_root() {
        return eprintln!("nothing is forbidden here");
    }
    room.make("from/a", "one");
    room.make("from/closed/b", "two");
    set_permissions(room.0.join("from/closed"), Permissions::from_mode(0o555)).unwrap();
    let done = do_it(Way::Move, &[&room.0.join("from")], &other.0);
    // One went, and the other one could not.
    assert_eq!((done.failures.len(), room.names("from")), (1, vec!["closed".to_string()]));
    undo(done.steps, DATE);
    assert_eq!(room.text("from/closed/b"), "two");
    assert_eq!(room.text("from (2)/a"), "one");
}

#[test]
fn what_cannot_be_replaced_stays() {
    if is_root() {
        return eprintln!("nothing is forbidden here");
    }
    let room = Room::new("replace");
    room.make("from/a/new", "new");
    room.make("to/a/old", "old");
    // A folder in which nobody may write cannot go to another one.
    set_permissions(room.0.join("from/a"), Permissions::from_mode(0o555)).unwrap();
    let job = job(Way::Move, &[&room.0.join("from/a")], &room.0.join("to"), Clash::Replace);
    let done = run(&job, &Progress::default());
    assert_eq!((done.failures.len(), done.steps.len()), (1, 0));
    assert_eq!((room.text("to/a/old"), room.text("from/a/new")), ("old".into(), "new".into()));
}

#[test]
fn a_trash_of_somebody_else_gets_nothing() {
    let room = Room::new("strange-trash");
    let own = room.0.join(format!(".Trash-{}", rustix::process::getuid().as_raw()));
    create_dir(&own).unwrap();
    assert_eq!(trash::trash_of_disk(&room.0).unwrap(), own);
    if !is_root() {
        return eprintln!("only root can give something away");
    }
    std::os::unix::fs::chown(&own, Some(4242), None).unwrap();
    assert!(trash::trash_of_disk(&room.0).is_err());
}

#[test]
fn two_change_places() {
    let room = Room::new("places");
    room.make("new/a", "new");
    let (new, place) = (room.0.join("new"), room.0.join("place"));
    change_places(&new, &place).unwrap();
    assert_eq!((room.names(""), room.text("place/a")), (vec!["place".to_string()], "new".into()));
    room.make("new/a", "newer");
    change_places(&new, &place).unwrap();
    assert_eq!((room.text("place/a"), room.text("new/a")), ("newer".into(), "new".into()));
    assert!(change_places(&room.0.join("none"), &place).is_err());
    assert_eq!(room.text("place/a"), "newer");
}

#[test]
fn another_file_of_the_same_size_and_time_stays() {
    let room = Room::new("same");
    let path = room.make("a", "one");
    let time = path.metadata().unwrap().modified().unwrap();
    let progress = Progress::default();
    let mut copier = Copier::new(&progress);
    copier.copy(&path, &room.0.join("b")).unwrap();
    let other = room.make("other", "two");
    std::fs::File::options().write(true).open(&other).unwrap().set_modified(time).unwrap();
    std::fs::rename(&other, &path).unwrap();
    assert_eq!(copier.remove_sources().unwrap_err().kind(), ErrorKind::ResourceBusy);
    assert!(!copier.has_removed && room.text("a") == "two");
}

#[test]
fn a_file_with_holes_that_gets_shorter_has_changed() {
    let room = Room::new("shorter");
    let path = room.0.join("a");
    let file = std::fs::File::create(&path).unwrap();
    const STEP: u64 = 1 << 20;
    (0..20_000).for_each(|part| _ = file.write_at(b"x", part * STEP).unwrap());
    let progress = Progress::default();
    let done = std::thread::scope(|scope| {
        let copy = scope.spawn(|| Copier::new(&progress).copy(&path, &room.0.join("b")));
        while progress.done.load(Relaxed) < 100 * STEP {
            std::thread::yield_now();
        }
        file.set_len(STEP).unwrap();
        copy.join().unwrap()
    });
    assert_eq!(done.unwrap_err().kind(), ErrorKind::ResourceBusy);
}

#[test]
fn a_copy_to_another_disk_is_written_when_it_is_done() {
    let (room, other) = (Room::new("written"), Room::in_folder(Path::new("/var/tmp"), "written"));
    let path = room.make("a", &"text".repeat(1 << 20));
    let is_other = !is_same_disk(&path, &other.0);
    assert!(do_it(Way::Copy, &[&path], &other.0).failures.is_empty());
    // It tells which parts have no place on the disk yet.
    let told = std::process::Command::new("/usr/sbin/filefrag").arg("-v").arg(other.0.join("a")).output();
    match told {
        Ok(told) if is_other && told.status.success() => {
            let told = String::from_utf8_lossy(&told.stdout).into_owned();
            assert!(!told.contains("delalloc"), "{told}");
        }
        _ => eprintln!("nobody can tell here whether it is written"),
    }
}

/// Runs a test once more where it can mount something that nobody else sees. Whether this is there.
fn can_mount(test: &str) -> bool {
    if std::env::var_os("PLUMORA_CAN_MOUNT").is_some() {
        return true;
    }
    let apart = || std::process::Command::new("unshare");
    if !apart().args(["-rm", "true"]).status().is_ok_and(|status| status.success()) {
        eprintln!("nothing can be mounted here");
        return false;
    }
    let own = std::env::current_exe().unwrap();
    let words = ["--exact", test, "--nocapture"];
    let done = apart().arg("-rm").arg(own).args(words).env("PLUMORA_CAN_MOUNT", "1").output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&[done.stdout, done.stderr].concat()));
    false
}

fn mount(words: &[&OsStr]) {
    assert!(std::process::Command::new("mount").args(words).status().unwrap().success());
}

#[test]
fn deleting_stops_at_another_disk() {
    if !can_mount("files::tests::deleting_stops_at_another_disk") {
        return;
    }
    let room = Room::new("mounted");
    room.make("elsewhere/b", "stays");
    room.make("a/deep/c", "goes");
    room.make("a/d", "goes");
    let (disk, twice) = (room.0.join("a/disk"), room.0.join("a/deep/twice"));
    [&disk, &twice].into_iter().for_each(|folder| create_dir(folder).unwrap());
    let [tmpfs, kind, bind] = ["tmpfs", "-t", "--bind"].map(OsStr::new);
    mount(&[kind, tmpfs, tmpfs, disk.as_os_str()]);
    mount(&[bind, room.0.join("elsewhere").as_os_str(), twice.as_os_str()]);
    room.make("a/disk/e", "stays");

    let done = delete(&[room.0.join("a")]);
    let mut left: Vec<_> =
        done.failures.iter().map(|failure| (&failure.path, failure.error.kind())).collect();
    left.sort_by_key(|(path, _)| *path);
    assert_eq!((room.text("a/disk/e"), room.text("elsewhere/b")), ("stays".into(), "stays".into()));
    assert_eq!(left, [(&twice, ErrorKind::CrossesDevices), (&disk, ErrorKind::CrossesDevices)]);
    assert_eq!(
        (room.names("a"), room.names("a/deep")),
        (vec!["deep".into(), "disk".into()], vec!["twice".into()])
    );
    // Also if it is the disk itself.
    assert_eq!(delete(std::slice::from_ref(&disk)).failures.len(), 1);
    assert_eq!(room.text("a/disk/e"), "stays");
    for place in [&disk, &twice] {
        assert!(std::process::Command::new("umount").arg(place).status().unwrap().success());
    }
    assert!(delete(&[room.0.join("a")]).failures.is_empty());
    assert_eq!(room.names(""), ["elsewhere"]);
}

#[test]
fn what_a_copy_has_left_goes_after_a_day() {
    let room = Room::new("left");
    let later = |hours: u64| SystemTime::now() + std::time::Duration::from_secs(hours * 3600);
    let path = room.make("a", "new");
    let job = job(Way::Copy, &[&path], &room.0.join("to"), Clash::Both);
    let (file, folder, held) = (hidden_name(&job.folder), hidden_name(&job.folder), hidden_name(&job.folder));
    room.make("elsewhere/b", "stays");
    create_dir_all(folder.join("closed")).unwrap();
    write(folder.join("closed/c"), "part").unwrap();
    symlink(room.0.join("elsewhere"), folder.join("link")).unwrap();
    set_permissions(folder.join("closed"), Permissions::from_mode(0o555)).unwrap();
    write(&file, "part").unwrap();
    // What another one still writes, a link, and what only looks like one.
    let mut kept = vec![hidden_name(&job.folder), held.clone()];
    symlink(room.0.join("elsewhere"), &kept[0]).unwrap();
    let progress = Progress::default();
    let mut copier = Copier::new(&progress);
    copier.copy(&path, &held).unwrap();
    let odd = [".plumora-7", ".plumora-7-12", ".plumora--0123456789abcdef", ".plumora-7-0123456789ABCDEF"];
    let more = [".plumora-7-0123456789abcdef.txt", ".plumora-7-0123456789abcdef-old", ".plumora-new"];
    kept.extend(odd.iter().chain(&more).map(|name| room.make(&format!("to/{name}"), "mine")));
    let there = |path: &PathBuf| path.symlink_metadata().is_ok();

    remove::clear_left_overs(&job, later(23));
    assert!(there(&file) && there(&folder));
    // Somebody takes something out of it.
    let rescue = Job { sources: vec![folder.join("closed/c")], ..job.clone() };
    remove::clear_left_overs(&rescue, later(25));
    assert!(there(&file) && there(&folder));
    remove::clear_left_overs(&job, later(25));
    assert!(!there(&file) && !there(&folder));
    assert!(kept.iter().all(there), "{:?}", room.names("to"));
    assert_eq!(room.text("elsewhere/b"), "stays");
    // It is no longer written.
    drop(copier);
    // A program that another test starts has the lock too until its own file is read.
    for _ in 0..100 {
        remove::clear_left_overs(&job, later(25));
        if !there(&held) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!there(&held) && there(&kept[0]));
}

#[test]
fn what_somebody_else_has_left_stays() {
    if !is_root() {
        return eprintln!("only root can give something away");
    }
    let room = Room::new("others");
    let job = job(Way::Copy, &[], &room.0, Clash::Both);
    let path = hidden_name(&room.0);
    write(&path, "theirs").unwrap();
    std::os::unix::fs::chown(&path, Some(4242), None).unwrap();
    remove::clear_left_overs(&job, SystemTime::now() + std::time::Duration::from_secs(90_000));
    assert!(path.exists());
}

#[test]
fn a_very_deep_folder_is_removed() {
    if !is_with_few_files("a_very_deep_folder_is_removed") {
        return;
    }
    let room = Room::new("deep-gone");
    let from = deep_folder(&room);
    // Beside it something that must still be found on the way back.
    write(from.join("d/d/beside"), "text").unwrap();
    let failures = with_few_files(move || remove::remove(&from));
    assert!(failures.is_empty(), "{failures:?}");
    assert!(room.0.read_dir().unwrap().next().is_none());
}

#[test]
fn what_has_only_one_name_is_no_left_over() {
    let name = only_name(Path::new("/a"));
    assert_eq!(name.parent(), Some(Path::new("/a")));
    assert!(!is_hidden_name(name.file_name().unwrap()));
    assert!(is_hidden_name(hidden_name(Path::new("/a")).file_name().unwrap()));
}
