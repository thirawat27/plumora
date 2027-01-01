//! Real programs, started from a process that is like the bar: its input is the connection to the window manager.

use std::ffi::OsString;
use std::fs::{self, File};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use plumora_programs::{Program, Start, StartError, Target, Why, on_crash, run};

struct Disk {
    folder: PathBuf,
    /// A script that is still written while another test starts something is busy, and does not start.
    _turn: MutexGuard<'static, ()>,
}

impl Disk {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("plumora-start-{}-{name}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        static TURN: Mutex<()> = Mutex::new(());
        Self { folder: root, _turn: TURN.lock().unwrap_or_else(PoisonError::into_inner) }
    }

    fn script(&self, name: &str, text: &str) -> String {
        let path = self.folder.join(name);
        fs::write(&path, format!("#!/bin/sh\ncd {}\n{text}\n", self.folder.display())).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_string()
    }

    fn program(&self, lines: &str) -> Program {
        let path = self.folder.join("it.desktop");
        fs::write(&path, format!("[Desktop Entry]\nType=Application\nName=It\n{lines}\n")).unwrap();
        Program::read(&path, &[]).unwrap()
    }

    fn wait_for(&self, name: &str) -> String {
        wait(|| fs::read_to_string(self.folder.join(name)).ok()).unwrap_or_else(|| panic!("no {name}"))
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn wait<T>(mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Some(found) = look() {
            return Some(found);
        }
        sleep(Duration::from_millis(20));
    }
    None
}

fn open_files(process: &Path) -> Vec<(OsString, PathBuf)> {
    let files = fs::read_dir(process.join("fd")).unwrap().map(|it| it.unwrap());
    // One may be closed in the meantime.
    let mut open: Vec<_> = files.filter_map(|it| Some((it.file_name(), fs::read_link(it.path()).ok()?))).collect();
    open.sort();
    open
}

/// Runs one of the tests below as a process of its own.
fn run_as_bar(test: &str, disk: &Disk, variables: &[(&str, &str)], input: OwnedFd) -> ExitStatus {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--exact", test, "--ignored"]).env("PLUMORA_TEST_FOLDER", &disk.folder).stdin(input);
    command.envs(variables.iter().copied()).status().unwrap()
}

#[test]
#[ignore = "a part of a_program_lives_alone"]
fn bar_that_crashes() {
    let folder = PathBuf::from(std::env::var_os("PLUMORA_TEST_FOLDER").unwrap());
    let _file = File::open("/etc/passwd").unwrap();
    let _sockets = UnixStream::pair().unwrap();
    let _changes = plumora_programs::Changes::new(&plumora_programs::Folders::of_session()).unwrap();
    let program = Program::read(&folder.join("it.desktop"), &[]).unwrap();
    program.start(&Start { token: Some("token-1"), ..Start::default() }).unwrap();
    program.start(&Start { action: Some("other"), ..Start::default() }).unwrap();
    program.start(&Start { action: Some("quiet"), ..Start::default() }).unwrap();
    // Before a crash the program must be there, or this shows nothing.
    assert!(wait(|| folder.join("ready").exists().then_some(())).is_some());
    std::process::abort();
}

#[test]
fn a_program_lives_alone() {
    let disk = Disk::new("alone");
    let script = disk.script(
        "it",
        "env > env.new; mv env.new env; cut -d' ' -f1,4,5 /proc/$$/stat > ids; pwd > /dev/null\n\
         touch ready; while [ ! -e go ]; do sleep 0.05; done\n\
         cut -d' ' -f4 /proc/$$/stat > after.new; mv after.new after",
    );
    let other = disk.script("other", "env > other.new; mv other.new other-env");
    // A shell has files of its own open, `sleep` has none.
    let quiet = disk.script("quiet", "echo $$ > quiet.new; mv quiet.new quiet-id; exec sleep 60");
    let mut lines = format!("Exec={script}\nActions=other;quiet;\n");
    for (id, script) in [("other", other), ("quiet", quiet)] {
        lines += &format!("[Desktop Action {id}]\nName=Other\nExec={script}\n");
    }
    disk.program(&lines);
    let (_manager, connection) = UnixStream::pair().unwrap();
    let variables = [
        ("WAYLAND_SOCKET", "0"),
        ("WAYLAND_DISPLAY", "wayland-7"),
        ("XDG_ACTIVATION_TOKEN", "old"),
        ("DESKTOP_STARTUP_ID", "old"),
    ];
    let ended = run_as_bar("bar_that_crashes", &disk, &variables, connection.into());
    assert_eq!(ended.signal(), Some(6), "{ended}");

    let id = disk.wait_for("quiet-id").trim().to_string();
    let process = Path::new("/proc").join(&id);
    let is_sleep = || fs::read_to_string(process.join("comm")).is_ok_and(|it| it == "sleep\n");
    assert!(wait(|| is_sleep().then_some(())).is_some());
    // While it begins it opens its libraries. What it has from the bar stays open.
    let wanted = ["0", "1", "2"].map(|it| (it.into(), "/dev/null".into()));
    let mut open = Vec::new();
    let is_alone = wait(|| {
        open = open_files(&process);
        (open == wanted).then_some(())
    });
    // Not every system has a program for it, but every shell can do it.
    assert!(Command::new("sh").args(["-c", "kill \"$1\"", "sh", &id]).status().unwrap().success());
    assert!(is_alone.is_some(), "{open:?}");

    let env = disk.wait_for("env");
    let has = |line: &str| env.lines().any(|it| it == line);
    assert!(has("WAYLAND_DISPLAY=wayland-7") && has("XDG_ACTIVATION_TOKEN=token-1"), "{env}");
    assert!(!env.contains("WAYLAND_SOCKET") && !env.contains("DESKTOP_STARTUP_ID"), "{env}");
    assert!(!disk.wait_for("other-env").contains("XDG_ACTIVATION_TOKEN"));

    // It leads its own group, and goes on without the bar.
    let ids = disk.wait_for("ids");
    let ids: Vec<&str> = ids.split_whitespace().collect();
    assert_eq!(ids[0], ids[2]);
    fs::write(disk.folder.join("go"), "").unwrap();
    assert_ne!(disk.wait_for("after").trim(), ids[1]);
}

#[test]
fn a_program_that_ends_leaves_nothing() {
    let disk = Disk::new("zombie");
    let script = disk.script("it", "echo $$ >> ended");
    let program = disk.program(&format!("Exec={script}"));
    for _ in 0..20 {
        program.start(&Start::default()).unwrap();
    }
    let ids = wait(|| {
        let text = fs::read_to_string(disk.folder.join("ended")).ok()?;
        (text.lines().count() == 20).then_some(text)
    });
    let ids = ids.unwrap();
    let is_gone = || ids.lines().all(|it| !Path::new("/proc").join(it).exists());
    assert!(wait(|| is_gone().then_some(())).is_some());
}

#[test]
fn files_come_to_the_program() {
    let disk = Disk::new("files");
    let script = disk.script("it", "echo \"$(printf '<%s>' \"$@\")\" >> got");
    let targets = [Target::File("/tmp/a b".into()), Target::Address("https://example.org/?a=1&b".into())];
    let start = |line: &str| disk.program(line).start(&Start { targets: &targets, ..Start::default() });
    start(&format!("Exec={script} --new %U")).unwrap();
    let is_there = |wanted: &str| {
        wait(|| fs::read_to_string(disk.folder.join("got")).ok()?.lines().any(|it| it == wanted).then_some(()))
            .is_some()
    };
    assert!(is_there("<--new></tmp/a b><https://example.org/?a=1&b>"));
    // One after the other for a program that takes one.
    start(&format!("Exec={script} %u")).unwrap();
    assert!(is_there("</tmp/a b>") && is_there("<https://example.org/?a=1&b>"));
    let said = start(&format!("Exec={script}")).unwrap_err().to_string();
    assert_eq!(said, "It does not open files");
    let said = start(&format!("Exec={script} %f")).unwrap_err().to_string();
    assert_eq!(said, "It opens only files on this computer, not https://example.org/?a=1&b");
}

#[test]
fn it_starts_in_its_folder() {
    let disk = Disk::new("folder");
    let inner = disk.folder.join("inner");
    fs::create_dir(&inner).unwrap();
    let script = format!("sh -c 'pwd > {}/$0.new; mv {0}/$0.new {0}/$0'", disk.folder.display());
    disk.program(&format!("Exec={script} there\nPath={}", inner.display())).start(&Start::default()).unwrap();
    assert_eq!(disk.wait_for("there").trim(), inner.to_str().unwrap());
    // One that is gone does not keep it from starting.
    disk.program(&format!("Exec={script} home\nPath=/no/such/folder")).start(&Start::default()).unwrap();
    assert_eq!(disk.wait_for("home").trim(), std::env::var("HOME").unwrap());
}

#[test]
fn what_cannot_start_says_why() {
    let disk = Disk::new("errors");
    let error = |lines: &str| disk.program(lines).start(&Start::default()).unwrap_err();
    assert_eq!(error("Exec=no-such-program").to_string(), "It cannot start: no-such-program is not installed");
    assert_eq!(error("Exec=env A=b no-such").to_string(), "It cannot start: no-such is not installed");
    assert!(matches!(error("Exec=no-such\nTerminal=true"), StartError::Missing { .. }));
    assert!(matches!(error("Exec=\"a"), StartError::Broken { .. }));
    assert!(matches!(error("Exec=%f"), StartError::Broken { .. }));
    let broken = disk.folder.join("broken");
    fs::write(&broken, "#!/no/such/shell\n").unwrap();
    fs::set_permissions(&broken, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(error(&format!("Exec={}", broken.display())), StartError::Failed { .. }));
    let program = disk.program("Exec=true");
    let error = program.start(&Start { action: Some("x"), ..Start::default() }).unwrap_err();
    assert_eq!(error.to_string(), "It has no action x");
}

#[test]
#[ignore = "a part of a_program_without_a_window_gets_a_terminal"]
fn bar_with_another_path() {
    let folder = PathBuf::from(std::env::var_os("PLUMORA_TEST_FOLDER").unwrap());
    let started = Program::read(&folder.join("it.desktop"), &[]).unwrap().start(&Start::default());
    fs::write(folder.join("result"), started.map_or_else(|it| it.to_string(), |()| "started".into())).unwrap();
}

#[test]
fn a_program_without_a_window_gets_a_terminal() {
    let disk = Disk::new("terminal");
    let script = disk.script("it", "");
    disk.program(&format!("Exec={script} \"a b\"\nTerminal=true"));
    // Only what is in this folder is installed.
    let run = || {
        let _ = fs::remove_file(disk.folder.join("result"));
        let null = File::open("/dev/null").unwrap();
        let path = disk.folder.to_str().unwrap();
        assert!(run_as_bar("bar_with_another_path", &disk, &[("PATH", path), ("TERMINAL", "")], null.into()).success());
        disk.wait_for("result")
    };
    assert_eq!(run(), "It needs a terminal, and none is installed");
    let say = |name: &str| format!("printf '<%s>' \"$@\" > {name}.new; /bin/mv {name}.new {name}");
    disk.script("xterm", &say("by-xterm"));
    assert_eq!(run(), "started");
    assert_eq!(disk.wait_for("by-xterm"), format!("<-e><{script}><a b>"));
    disk.script("xdg-terminal-exec", &say("by-chooser"));
    assert_eq!(run(), "started");
    assert_eq!(disk.wait_for("by-chooser"), format!("<{script}><a b>"));
}

#[test]
fn a_command_without_a_file_starts_or_says_why_not() {
    let disk = Disk::new("run");
    let script = disk.script("tool", "echo \"$1\" > said");
    run(&[script.into(), "a b".into()]).unwrap();
    assert!(wait(|| (disk.wait_for("said") == "a b\n").then_some(())).is_some());
    for wrong in [vec![], vec![OsString::from("no-such-program")]] {
        assert!(matches!(run(&wrong), Err(StartError::Missing { .. })));
    }
}

#[test]
fn somebody_hears_of_one_that_ends_by_itself() {
    let (tell, heard) = channel();
    let tell = Mutex::new(tell);
    on_crash(move |crashed| tell.lock().unwrap().send(crashed).unwrap());
    let disk = Disk::new("crash");
    let script = disk.script("it", "kill -$1 $$; sleep 20");
    let start = |signal: &str| {
        disk.program(&format!("Exec=env SECRET=word {script} {signal}")).start(&Start::default()).unwrap();
    };
    // Only the second one was nobody's wish.
    start("TERM");
    start("SEGV");
    let crashed = heard.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!((crashed.program.as_str(), crashed.name.as_str(), crashed.why), ("it", "It", Why::Signal(11)));
    assert_eq!(crashed.file, PathBuf::from(&script));
    assert!(!format!("{crashed:?}").contains("word"));
    assert!(heard.recv_timeout(Duration::from_millis(300)).is_err());
}
