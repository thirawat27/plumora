//! Runs the program with a window manager that is only a script. The login screen finds no window manager then, and ends.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

struct Folder(PathBuf);

/// Another process writes it. While this one has a file open for writing, a test beside this one may start a program,
/// which has it open as well for a moment, and then nobody can start the file.
fn write_program(path: &Path, does: &str) {
    let write = "printf '#!/bin/sh\\n%s\\n' \"$1\" > \"$0\" && chmod 755 \"$0\"";
    let written = Command::new("/bin/sh").arg("-c").arg(write).arg(path).arg(does).status().unwrap();
    assert!(written.success());
}

impl Folder {
    fn new(name: &str, manager: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-greeter-{}-{name}", std::process::id()));
        fs::create_dir_all(folder.join("temp")).unwrap();
        write_program(&folder.join("luminus"), manager);
        write_program(&folder.join("luminus-plain"), "echo plain >&2; exit 3");
        Self(folder)
    }

    /// As greetd starts it on a computer without logind.
    fn greeter(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plumora-greeter"));
        command.env("PLUMORA_PROGRAMS", &self.0).env("TMPDIR", self.0.join("temp")).env("HOME", &self.0);
        command.env_remove("XDG_RUNTIME_DIR").env("GREETD_SOCK", self.0.join("greetd.sock"));
        command.env("LANG", "C").env("XKB_DEFAULT_LAYOUT", "us").stderr(Stdio::piped());
        command
    }

    fn left(&self) -> usize {
        fs::read_dir(self.0.join("temp")).unwrap().count()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn said(ended: &Output) -> String {
    String::from_utf8(ended.stderr.clone()).unwrap()
}

#[test]
fn the_window_manager_gets_its_settings_and_nothing_of_greetd() {
    let folder = Folder::new(
        "settings",
        "[ \"$1 $2 $3\" = '--ready 1 --config' ] && grep -q '^usual keys = no' \"$4\" || exit 9\n\
         [ -z \"$GREETD_SOCK\" ] && [ \"$(stat -c %a \"$XDG_RUNTIME_DIR\")\" = 700 ] || exit 8\n\
         printf 'wayland-7\\n\\n'; exec >&-; sleep 0.3; exit 4",
    );
    let ended = folder.greeter().output().unwrap();
    assert_eq!(ended.status.code(), Some(1));
    let said = said(&ended);
    assert!(said.ends_with("plumora-greeter: the window manager has ended: exit status: 4\n"), "{said}");
    assert_eq!(folder.left(), 0, "its own folder is gone");
}

#[test]
fn a_computer_without_3d_gets_the_plain_window_manager() {
    let folder = Folder::new("plain", "echo one >&2; exit 3");
    let ended = folder.greeter().output().unwrap();
    assert_eq!(said(&ended), "one\nplain\nplumora-greeter: the window manager did not start: exit status: 3\n");

    let folder = Folder::new("no", "exit 5");
    let ended = folder.greeter().output().unwrap();
    assert_eq!(said(&ended), "plumora-greeter: the window manager did not start: exit status: 5\n");
}

#[test]
fn a_screen_that_always_breaks_is_given_up() {
    let folder = Folder::new(
        "breaks",
        "trap 'echo gone >&2; exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; while :; do sleep 0.05; done",
    );
    let begun = Instant::now();
    let ended = folder.greeter().output().unwrap();
    let said = said(&ended);
    assert_eq!(ended.status.code(), Some(1));
    assert_eq!(said.matches("the login screen has ended").count(), 5, "{said}");
    assert!(said.ends_with("gone\nplumora-greeter: the login screen ends again and again\n"), "{said}");
    assert!(begun.elapsed() < Duration::from_secs(20));
}

#[test]
fn it_ends_both_when_greetd_wants_it() {
    let folder = Folder::new(
        "ends",
        "trap 'echo gone >&2; exit 0' TERM; printf 'wayland-7\\n\\n'; exec >&-; echo there > \"$0.there\"\n\
         while :; do sleep 0.05; done",
    );
    let child = folder.greeter().spawn().unwrap();
    let there = folder.0.join("luminus.there");
    assert!((0..500).any(|_| there.exists() || {
        std::thread::sleep(Duration::from_millis(10));
        false
    }));
    let pid = rustix::process::Pid::from_child(&child);
    rustix::process::kill_process(pid, rustix::process::Signal::TERM).unwrap();
    let ended = child.wait_with_output().unwrap();
    assert!(ended.status.success(), "{}", said(&ended));
    assert!(said(&ended).contains("gone\n"));
    assert_eq!(folder.left(), 0);
}

#[test]
fn it_says_what_it_is() {
    let ended = Command::new(env!("CARGO_BIN_EXE_plumora-greeter")).arg("--help").output().unwrap();
    assert!(ended.status.success() && String::from_utf8(ended.stdout).unwrap().contains("/etc/greetd/config.toml"));
    let ended = Command::new(env!("CARGO_BIN_EXE_plumora-greeter")).arg("--login").output().unwrap();
    assert_eq!(ended.status.code(), Some(2));
}
