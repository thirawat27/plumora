//! The room of an extension of the desktop: smaller than that of a program with windows. It has no windows, no
//! sound, no graphics card and no files but its own. The desktop starts it and talks to it through its input and
//! output, see docs/extensions.md.

use super::{enter, fence, own_folder, real};
use crate::run;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

/// Tells the desktop that there is no room, and not that the extension has failed.
const NO_ROOM: i32 = 125;
/// Those that come with the desktop: they may run where rooms are not possible.
const OURS: &str = "/usr/share/plumora/extensions";
const PROGRAMS: &str = "/usr/local/bin:/usr/bin";
/// The language and the clock are all that goes along.
const GIVEN: [&str; 4] = ["LANG", "LANGUAGE", "LC_ALL", "TZ"];
/// What programs need of the settings of the system: the libraries, the certificates, the letters.
const SETTINGS: [&str; 9] = [
    "/etc/ld.so.cache",
    "/etc/alternatives",
    "/etc/localtime",
    "/etc/fonts",
    "/etc/ssl",
    "/etc/ca-certificates",
    "/etc/pki",
    "/etc/crypto-policies",
    "/etc/mime.types",
];
/// And only with the network.
const NAMES: [&str; 6] = [
    "/etc/resolv.conf",
    "/etc/hosts",
    "/etc/nsswitch.conf",
    "/etc/gai.conf",
    "/etc/services",
    "/etc/protocols",
];
/// For everything in the room together, where systemd can do that.
const TOGETHER: [&str; 4] = ["MemoryMax=300M", "MemorySwapMax=0", "TasksMax=64", "CPUQuota=50%"];
const MEGABYTE: u64 = 1 << 20;
/// For each process: how large a file can be, its memory, no dumps, and how many files are open. The numbers of
/// the kernel are the same on every processor for which there is a package.
const EACH: [(i32, u64); 4] = [(1, 64 * MEGABYTE), (2, 512 * MEGABYTE), (4, 0), (7, 256)];
/// How many processes there can be. The kernel counts those of this room alone, as it has its own list of users.
const PROCESSES: (i32, u64) = (6, 32);

unsafe extern "C" {
    fn setrlimit64(resource: i32, limit: *const [u64; 2]) -> i32;
    fn nice(more: i32) -> i32;
    fn prctl(option: i32, ...) -> i32;
}
const PR_SET_PDEATHSIG: i32 = 1;
const SIGKILL: std::ffi::c_ulong = 9;

#[derive(Debug, Default, PartialEq)]
struct Order<'a> {
    folder: &'a str,
    data: &'a str,
    net: bool,
    /// The name in the room, and the folder.
    read: Vec<(&'a str, &'a str)>,
    files: Vec<(&'a str, &'a str)>,
    program: &'a [&'a str],
}

/// The same with real paths, for Bubblewrap.
struct Room<'a> {
    folder: PathBuf,
    data: PathBuf,
    variables: Vec<(&'static str, OsString)>,
    net: bool,
    /// What can only be read: the place in the room, and what is there.
    shown: Vec<(PathBuf, PathBuf)>,
    program: &'a [&'a str],
}

/// `contain --extension <id> <folder> <data> [--net] [--read <name> <folder>] [--file <name> <file>] -- <program>`
pub fn start(words: &[&str]) -> Result<String, String> {
    // It becomes the room itself, so nothing comes back from there.
    let error = open(words).unwrap_or_else(|error| error);
    eprintln!("{error}");
    std::process::exit(NO_ROOM)
}

/// Whether there can be a room on this computer: says nothing, or why not.
pub fn can() -> Result<String, String> {
    run::need("bwrap", "bubblewrap")?;
    let mut bwrap = Command::new("bwrap");
    bwrap.args(["--unshare-all", "--unshare-user", "--disable-userns", "--ro-bind", "/usr", "/usr"]);
    for name in ["bin", "lib", "lib64"] {
        bwrap.args(["--symlink", &format!("usr/{name}"), &format!("/{name}")]);
    }
    let tried = bwrap.args(["--proc", "/proc", "--dev", "/dev", "--", "/usr/bin/true"]).output();
    let tried = tried.map_err(|error| format!("cannot run bwrap: {error}"))?;
    let why = String::from_utf8_lossy(&tried.stderr);
    if tried.status.success() { Ok(String::new()) } else { Err(why.trim().to_string()) }
}

/// Runs inside of the room, and becomes the program there.
pub fn limit(words: &[&str], is_room: bool) -> Result<String, String> {
    let [program, arguments @ ..] = words else { return Err("which program?".to_string()) };
    for (resource, most) in EACH.into_iter().chain(is_room.then_some(PROCESSES)) {
        // SAFETY: the kernel only reads two numbers.
        if unsafe { setrlimit64(resource, &[most, most]) } != 0 {
            return Err(format!("a limit cannot be set: {}", std::io::Error::last_os_error()));
        }
    }
    // SAFETY: whoever works for the person comes first; if that fails, nothing is lost.
    unsafe { nice(10) };
    let error = Command::new(program).args(arguments).exec();
    eprintln!("{program}: {error}");
    std::process::exit(127)
}

fn open(words: &[&str]) -> Result<String, String> {
    let order = read(words)?;
    if run::is_root() {
        return Err("a room for root would not be closed; start it without sudo".to_string());
    }
    let (folder, data) = (real(Path::new(order.folder))?, real(Path::new(order.data))?);
    let variables = GIVEN.iter().filter_map(|name| Some((*name, std::env::var_os(name)?))).collect();
    if let Err(why) = can() {
        if is_ours(&folder) {
            return Ok(open_ours(&folder, &data, variables, order.program));
        }
        return Err(why);
    }
    let home = real(&run::home()?)?;
    let mut shown = Vec::new();
    for (name, folder) in order.read {
        shown.push((Path::new("/read").join(below(name)?), own_folder(folder, &home)?));
    }
    for (name, file) in order.files {
        shown.push((Path::new("/files").join(below(name)?), real(Path::new(file))?));
    }
    let fence = match order.net.then(fence) {
        // Ours do not look at the X11 programs, and an older kernel is no reason to go without the weather.
        Some(Err(why)) if !is_ours(&folder) => return Err(why),
        fence => fence.and_then(Result::ok).flatten(),
    };
    let room = Room { folder, data, variables, net: order.net, shown, program: order.program };
    let mut command = if has_slices() {
        let mut systemd = Command::new("systemd-run");
        systemd.args(slice());
        systemd.arg("bwrap");
        systemd
    } else {
        Command::new("bwrap")
    };
    command.args(build(&room));
    if let Some(fence) = fence {
        // SAFETY: what runs between the fork and the start of the program is two calls of the kernel.
        unsafe { command.pre_exec(move || enter(&fence)) };
    }
    Err(format!("cannot run bwrap: {}", command.exec()))
}

/// Ours are as trustworthy as the desktop itself, but only if nobody else could have written them.
fn is_ours(folder: &Path) -> bool {
    folder.starts_with(OURS) && folder.metadata().is_ok_and(|about| about.uid() == 0)
}

fn open_ours(folder: &Path, data: &Path, variables: Vec<(&str, OsString)>, program: &[&str]) -> String {
    // SAFETY: it only asks for the end of this process with that of the desktop.
    unsafe { prctl(PR_SET_PDEATHSIG, SIGKILL) };
    let own = std::env::current_exe().unwrap_or_else(|_| "undora".into());
    let mut command = Command::new(own);
    command.env_clear().envs(variables).env("PATH", PROGRAMS).env("HOME", data).current_dir(folder);
    format!("cannot run undora: {}", command.args(["contain", "--limits-only"]).args(program).exec())
}

/// Whether systemd runs for this person and can count what is in the room. A computer without it has the limits of
/// each process, and the desktop looks at the sum now and then.
fn has_slices() -> bool {
    let manager =
        std::env::var_os("XDG_RUNTIME_DIR").map(|folder| Path::new(&folder).join("systemd/private"));
    manager.is_some_and(|socket| socket.exists()) && {
        let mut tried = Command::new("systemd-run");
        let tried =
            tried.args(slice()).arg("true").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        tried.status().is_ok_and(|status| status.success())
    }
}

fn slice() -> impl Iterator<Item = &'static str> {
    let limits = TOGETHER.into_iter().flat_map(|limit| ["--property", limit]);
    ["--user", "--scope", "--quiet", "--collect"].into_iter().chain(limits).chain(["--"])
}

fn read<'a>(words: &'a [&'a str]) -> Result<Order<'a>, String> {
    let [_id, folder, data, rest @ ..] = words else { return Err("which extension?".to_string()) };
    let (mut order, mut rest) = (Order { folder, data, ..Order::default() }, rest);
    loop {
        rest = match rest {
            ["--net", after @ ..] => {
                order.net = true;
                after
            }
            ["--read", name, folder, after @ ..] => {
                order.read.push((name, folder));
                after
            }
            ["--file", name, file, after @ ..] => {
                order.files.push((name, file));
                after
            }
            ["--", program @ ..] if !program.is_empty() => {
                order.program = program;
                return Ok(order);
            }
            _ => return Err("this is no order for the room of an extension".to_string()),
        }
    }
}

/// A place below another one, and nowhere else.
fn below(name: &str) -> Result<&Path, String> {
    let path = Path::new(name);
    let is_plain = path.components().all(|part| matches!(part, Component::Normal(_)));
    if name.is_empty() || !is_plain { Err(format!("{name:?} is no name for the room")) } else { Ok(path) }
}

/// The words for Bubblewrap, one after the other.
fn build(room: &Room) -> Vec<OsString> {
    let mut all: Vec<OsString> = Vec::new();
    let mut add = |words: &[&dyn AsRef<OsStr>]| all.extend(words.iter().map(|word| word.as_ref().into()));

    // Without rooms in the room: they are the way to most faults of the kernel.
    add(&[&"--unshare-all", &"--unshare-user", &"--disable-userns", &"--new-session", &"--die-with-parent"]);
    if room.net {
        add(&[&"--share-net"]);
    }
    add(&[&"--clearenv", &"--setenv", &"PATH", &PROGRAMS, &"--setenv", &"HOME", &"/data"]);
    for (name, value) in &room.variables {
        add(&[&"--setenv", name, value]);
    }
    add(&[&"--ro-bind", &"/usr", &"/usr"]);
    for name in ["bin", "sbin", "lib", "lib64"] {
        add(&[&"--symlink", &format!("usr/{name}"), &format!("/{name}")]);
    }
    for file in SETTINGS.iter().chain(NAMES.iter().filter(|_| room.net)) {
        add(&[&"--ro-bind-try", file, file]);
    }
    add(&[&"--proc", &"/proc", &"--dev", &"/dev"]);
    // A file there is memory too, so there is not much of it.
    add(&[&"--size", &(32 * MEGABYTE).to_string(), &"--tmpfs", &"/tmp"]);
    add(&[&"--ro-bind", &room.folder, &"/extension", &"--bind", &room.data, &"/data"]);
    for (place, what) in &room.shown {
        add(&[&"--ro-bind", what, place]);
    }
    // And nowhere else.
    add(&[&"--remount-ro", &"/dev", &"--remount-ro", &"/"]);
    add(&[&"--chdir", &"/extension", &"--", &"/usr/bin/undora", &"contain", &"--limits"]);
    all.extend(room.program.iter().map(OsString::from));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_desktop_are_read() {
        let words =
            ["org.a", "/a", "/d", "--net", "--read", "pictures", "/home/m/Pictures", "--", "sh", "--net"];
        let order = read(&words).unwrap();
        assert_eq!((order.folder, order.data, order.net), ("/a", "/d", true));
        assert_eq!(
            (order.read, order.program),
            (vec![("pictures", "/home/m/Pictures")], &["sh", "--net"][..])
        );
        for words in
            [&["org.a", "/a", "/d"][..], &["org.a", "/a", "/d", "--"], &["org.a"], &["a", "b", "c", "sh"]]
        {
            assert!(read(words).is_err(), "{words:?}");
        }
        assert!(below("0/a b.txt").is_ok());
        for name in ["", "/etc", "../a", "a/../../b"] {
            assert!(below(name).is_err(), "{name}");
        }
    }

    #[test]
    fn the_room_has_only_what_was_given() {
        let mut room = Room {
            folder: "/home/mali/.local/share/plumora/extensions/org.a".into(),
            data: "/home/mali/.local/share/plumora/extension-data/org.a".into(),
            variables: vec![("LANG", "th_TH.UTF-8".into())],
            net: false,
            shown: vec![("/read/pictures".into(), "/home/mali/Pictures".into())],
            program: &["python3", "a.py"],
        };
        let line = |room: &Room| {
            let words: Vec<_> = build(room).iter().map(|word| word.to_string_lossy().into_owned()).collect();
            format!(" {} ", words.join(" "))
        };
        let closed = line(&room);
        for part in [
            " --unshare-all ",
            " --die-with-parent ",
            " --clearenv ",
            " --ro-bind /home/mali/.local/share/plumora/extensions/org.a /extension ",
            " --bind /home/mali/.local/share/plumora/extension-data/org.a /data ",
            " --ro-bind /home/mali/Pictures /read/pictures ",
            " --remount-ro / --chdir /extension -- /usr/bin/undora contain --limits python3 a.py ",
        ] {
            assert!(closed.contains(part), "{part} is not in {closed}");
        }
        for part in
            ["--share-net", "resolv.conf", "wayland", "pipewire", "/dev/dri", "/sys", "/etc /etc", "/run"]
        {
            assert!(!closed.contains(part), "{part} is in {closed}");
        }
        assert_eq!(closed.matches(" --bind ").count(), 1);
        room.net = true;
        assert!(line(&room).contains(" --share-net ") && line(&room).contains("/etc/resolv.conf"));
    }

    #[test]
    fn only_the_system_can_do_without_a_room() {
        assert!(!is_ours(Path::new("/home/mali/.local/share/plumora/extensions/org.a")));
        assert!(!is_ours(Path::new("/usr/share/plumora/extensions-of-others")));
    }
}
