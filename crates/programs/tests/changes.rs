//! Programs come and go while somebody waits.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use plumora_programs::{Changes, Folders};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

struct Waiting {
    root: PathBuf,
    changes: Changes,
}

impl Waiting {
    fn new(name: &str, folders: &[&str]) -> Self {
        let root = std::env::temp_dir().join(format!("plumora-changes-{}-{name}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        for folder in folders {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let changes = Changes::new(&Folders::new(vec![root.join("own"), root.join("system")], None)).unwrap();
        Self { root, changes }
    }

    /// How often something changes in this time, as a program sees it that waits for the descriptor.
    fn count(&mut self, time: Duration) -> usize {
        let (end, mut count, mut wakes) = (Instant::now() + time, 0, 0);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let mut one = [PollFd::new(&self.changes, PollFlags::IN)];
            if poll(&mut one, Some(&Timespec::try_from(left).unwrap())).unwrap() == 0 {
                return count;
            }
            count += usize::from(self.changes.changed().unwrap());
            wakes += 1;
            assert!(wakes < 200, "it never becomes quiet");
        }
    }

    /// Whether something changes at all.
    fn hears(&mut self) -> bool {
        self.count(Duration::from_millis(900)) > 0
    }

    fn write(&self, path: &str) {
        fs::write(self.root.join(path), "x").unwrap();
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn many_changes_at_once_are_one() {
    let mut waiting = Waiting::new("many", &["own/applications", "system/applications/wine"]);
    assert!(!waiting.changes.changed().unwrap());
    assert!(!waiting.hears());
    for number in 0..50 {
        waiting.write(&format!("system/applications/{number}.desktop"));
    }
    assert_eq!(waiting.count(Duration::from_millis(1200)), 1);
    waiting.write("system/applications/wine/a.desktop");
    assert!(waiting.hears());
    fs::rename(waiting.root.join("system/applications/1.desktop"), waiting.root.join("away")).unwrap();
    assert!(waiting.hears());
    fs::remove_file(waiting.root.join("system/applications/2.desktop")).unwrap();
    assert!(waiting.hears());
    std::os::unix::fs::symlink("/x", waiting.root.join("own/applications/link.desktop")).unwrap();
    assert!(waiting.hears());
}

#[test]
fn other_files_do_not_count() {
    let mut waiting = Waiting::new("other", &["system/applications"]);
    for path in ["system/applications/mimeinfo.cache", "system/applications/a.desktop.new", "system/x", "x"] {
        waiting.write(path);
    }
    assert!(!waiting.hears());
    fs::rename(
        waiting.root.join("system/applications/a.desktop.new"),
        waiting.root.join("system/applications/a.desktop"),
    )
    .unwrap();
    assert!(waiting.hears());
}

#[test]
fn a_folder_that_comes_later_counts() {
    let mut waiting = Waiting::new("later", &[]);
    fs::create_dir(waiting.root.join("system")).unwrap();
    assert!(waiting.hears());
    fs::create_dir_all(waiting.root.join("system/applications/kde/deep")).unwrap();
    assert!(waiting.hears());
    waiting.write("system/applications/kde/deep/a.desktop");
    assert!(waiting.hears());
    // It goes and comes again.
    fs::remove_dir_all(waiting.root.join("system")).unwrap();
    assert!(waiting.hears());
    fs::create_dir_all(waiting.root.join("system/applications")).unwrap();
    assert!(waiting.hears());
    waiting.write("system/applications/b.desktop");
    assert!(waiting.hears());
    // Another one takes its place.
    fs::rename(waiting.root.join("system/applications"), waiting.root.join("old")).unwrap();
    assert!(waiting.hears());
    waiting.write("old/c.desktop");
    assert!(!waiting.hears());
}

#[test]
fn icons_that_come_later_count() {
    let mut waiting = Waiting::new("icons", &["system/applications", "system/icons/hicolor/48x48/apps"]);
    waiting.write("system/icons/hicolor/icon-theme.cache");
    assert!(waiting.hears());
}

#[test]
fn an_installation_that_takes_long_does_not_hide_its_end() {
    let mut waiting = Waiting::new("long", &["system/applications"]);
    let root = waiting.root.clone();
    let writer = std::thread::spawn(move || {
        for number in 0..15 {
            fs::write(Path::new(&root).join(format!("system/applications/{number}.desktop")), "").unwrap();
            sleep(Duration::from_millis(100));
        }
    });
    let count = waiting.count(Duration::from_millis(2500));
    writer.join().unwrap();
    assert!((2..=6).contains(&count), "{count}");
}

#[test]
fn another_choice_of_programs_is_heard() {
    let mut waiting = Waiting::new("choice", &["own/applications", "system"]);
    assert!(!waiting.hears());
    waiting.write("own/applications/notes.txt");
    assert!(!waiting.hears());
    waiting.write("own/applications/mimeapps.list");
    assert!(waiting.hears());
    fs::create_dir_all(waiting.root.join("system/applications")).unwrap();
    assert!(waiting.hears());
    waiting.write("system/applications/plumora-mimeapps.list");
    assert!(waiting.hears());
}
