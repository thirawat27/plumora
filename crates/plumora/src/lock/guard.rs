//! Locks the screen, and keeps it locked. The guard starts the lock screen again whenever that ends without
//! having been opened. It draws nothing and asks nobody, so that there is little that can go wrong in it.

use super::pam::{self, PATH};
use crate::style::Style;
use crate::words::{Language, Word};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, Signal, WaitOptions, kill_process, waitpid};
use std::error::Error;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What the lock screen tells the guard, and the guard the one that waits.
pub const LOCKED: u8 = b'L';
/// Something else has locked the screen already.
pub const TAKEN: u8 = b'D';
/// The compositor cannot do it.
pub const IMPOSSIBLE: u8 = b'F';
/// The person is back.
pub const OPENED: u8 = b'O';

/// So long the computer waits for the lock before it takes the old one. Both together have to be there in five
/// seconds: then the computer sleeps, whether it is locked or not.
const PATIENCE: Duration = Duration::from_secs(4);
/// The other lock may have come only now, and its picture a moment later.
const MOMENT: Duration = Duration::from_millis(300);
/// So long a screensaver that has only begun may take until it hears that somebody wants a real lock.
const DEAF: Duration = Duration::from_secs(1);
/// The answer whether there is a password can come from another computer. Without one there is a password.
const ANSWER: Duration = Duration::from_secs(1);
/// A lock screen that lived so long was not broken from the start.
const LIFE: Duration = Duration::from_secs(20);

/// Nobody may read this process, attach to it or find it on the disk after a crash. An `exec` takes the first
/// away, so every part does it for itself.
pub fn hide(name: &std::ffi::CStr) {
    use rustix::process::{DumpableBehavior, Resource, Rlimit, set_dumpable_behavior, setrlimit};
    _ = rustix::thread::set_name(name);
    if let Err(error) = set_dumpable_behavior(DumpableBehavior::NotDumpable) {
        eprintln!("others can read this process: {error}");
    }
    _ = setrlimit(Resource::Core, Rlimit { current: Some(0), maximum: Some(0) });
}

/// Where a lock screen hears that something has changed: `harden` ends the time in which it opens without a
/// password, and `news` is a message that has come. There is no word that opens.
pub fn ear() -> Option<PathBuf> {
    crate::socket().map(|socket| socket.with_file_name("plumora-lock"))
}

/// Says whether a lock hears it. Mostly there is none.
pub fn tell(word: &str) -> bool {
    let (Some(ear), Ok(socket)) = (ear(), UnixDatagram::unbound()) else { return false };
    socket.set_nonblocking(true).is_ok() && socket.send_to(word.as_bytes(), ear).is_ok()
}

/// Tells the desktop that the screen is open again. Nobody waits for this, but a desktop that hangs must not hold it
/// for ever.
fn tell_open() {
    let send = || {
        let socket = UnixDatagram::unbound()?;
        socket.set_write_timeout(Some(ANSWER))?;
        socket.send_to(b"locked\0no", crate::socket().ok_or(std::io::ErrorKind::NotFound)?)
    };
    if let Err(error) = send() {
        eprintln!("the desktop does not know that the screen is open: {error}");
    }
}

/// Ends the time without a password of the lock that is there.
fn harden() {
    let until = Instant::now() + DEAF;
    while !tell("harden") && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Whether the account has no password: whoever has none could not come back, such as in the trial system.
fn has_no_password() -> bool {
    let mut command = Command::new("passwd");
    // Not one of the same name in a folder of the person.
    command.arg("--status").env("PATH", PATH).stdin(Stdio::null()).stderr(Stdio::null());
    says_open(command, ANSWER)
}

/// Whether a program says in time that the account is open.
fn says_open(mut command: Command, most: Duration) -> bool {
    let (give, take) = std::sync::mpsc::channel();
    std::thread::spawn(move || give.send(command.output()));
    let output = take.recv_timeout(most).ok().and_then(Result::ok);
    output.is_some_and(|output| is_open_account(&String::from_utf8_lossy(&output.stdout)))
}

fn is_open_account(answer: &str) -> bool {
    answer.split_whitespace().nth(1) == Some("NP")
}

/// `plumora lock`: comes back once the screen is locked, or says that it is not.
pub fn lock(words: &[String]) -> Result<(), Box<dyn Error>> {
    let mut is_saver = false;
    for word in words {
        match word.as_str() {
            "--saver" => is_saver = true,
            // As gtklock calls it. It is always so.
            "--daemonize" => {}
            _ => return Err("it can be: lock [--saver]".into()),
        }
    }
    let style = Style::read();
    let is_free = has_no_password();
    // The first name is that of no screensaver.
    is_saver &= style.lock_saver > 0 && !style.old_lock;
    if is_free && !is_saver {
        return Ok(());
    }
    if !is_saver {
        tell("harden");
    }
    let mut front = None;
    if !style.old_lock {
        let can_ask = is_free || pam::is_there();
        if !can_ask {
            eprintln!("there is no PAM that could check a password");
        }
        for is_last in [false, true].into_iter().filter(|_| can_ask) {
            match start(is_saver, is_free) {
                Ok(word) => front = Some(word),
                Err(error) => eprintln!("the lock does not start: {error}"),
            }
            match front.as_mut().and_then(|front| wait(front, PATIENCE)) {
                // It was locked, and the person is back already.
                Some(LOCKED | OPENED) => return Ok(()),
                Some(TAKEN) => {
                    if !is_saver {
                        harden();
                    }
                    std::thread::sleep(MOMENT);
                    // The other one may just have ended with the right password. Then this one locks.
                    if is_saver || is_last {
                        return Ok(());
                    }
                }
                _ => break,
            }
        }
        if is_free {
            return Err("the screensaver does not start".into());
        }
        eprintln!("gtklock takes the place of the lock");
    }
    if old_lock(true) {
        return Ok(());
    }
    // It can have come late, and then the other one could not.
    if let Some(LOCKED | TAKEN) = front.as_mut().and_then(|front| wait(front, MOMENT)) {
        return Ok(());
    }
    let language = Language::of_session();
    let notice = crate::bus::Notice {
        program: "Plumora",
        icon: "/usr/share/plumora/notices/security.svg",
        title: language.say(Word::NotLocked),
        text: language.say(Word::NotLockedNote),
        urgency: 2,
        stays: true,
        ..Default::default()
    };
    if let Err(error) = crate::bus::show(&notice) {
        eprintln!("nobody hears of it: {error}");
    }
    Err("the screen is NOT locked".into())
}

/// Starts the guard, and gives back the pipe with its words.
fn start(is_saver: bool, is_free: bool) -> std::io::Result<OwnedFd> {
    let mut command = Command::new("/proc/self/exe");
    command.arg("lock-guard").args(is_saver.then_some("--saver")).args(is_free.then_some("--free"));
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
    let out = child.stdout.take().ok_or_else(|| std::io::Error::other("no pipe"))?;
    Ok(out.into())
}

/// The next word, if there is one in time.
fn wait(front: &mut OwnedFd, most: Duration) -> Option<u8> {
    let until = Instant::now() + most;
    loop {
        let rest = until.saturating_duration_since(Instant::now());
        let time = Timespec { tv_sec: rest.as_secs() as _, tv_nsec: rest.subsec_nanos() as _ };
        match poll(&mut [PollFd::new(front, PollFlags::IN)], Some(&time)) {
            Ok(0) => return None,
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return None,
        }
        let mut word = [0];
        return match rustix::io::read(&*front, &mut word) {
            Ok(1) => Some(word[0]),
            Err(rustix::io::Errno::INTR) => continue,
            _ => None,
        };
    }
}

/// Locks with gtklock, which stays installed for this. With `behind` it comes back once the screen is locked, else
/// once it is open again. It has the look of the login, if that can be written.
fn old_lock(behind: bool) -> bool {
    let run = |own: Option<String>| {
        let mut command = Command::new("gtklock");
        command.env("PATH", PATH);
        command.args(behind.then_some("--daemonize"));
        command.args(own.iter().flat_map(|own| ["--config", own]));
        let done = command.stdin(Stdio::null()).stdout(Stdio::null()).status();
        done.inspect_err(|error| eprintln!("gtklock: {error}")).is_ok_and(|status| status.success())
    };
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let own = folder.and_then(|folder| super::write_look(&folder).ok());
    (own.is_some() && run(own)) || run(None)
}

/// What the guard knows about the lock screens that it has started.
#[derive(Default)]
struct Tries {
    /// How many ended soon, one after the other.
    failed: u32,
    was_locked: bool,
}

/// What comes after one that has ended without being opened.
#[derive(Debug, PartialEq)]
enum Next {
    /// The next one, after this time, and whether it is as simple as it can be.
    Again(Duration, bool),
    Old,
    /// It never worked. Whoever waits for the lock takes another one.
    GiveUp,
}

impl Tries {
    fn next(&mut self, lived: Duration, has_hung: bool) -> Next {
        self.failed = match has_hung {
            // Each time this keeps the person out for long, so the second one is enough for the simple one.
            true => (self.failed + 1).max(2),
            false if lived >= LIFE => 1,
            false => self.failed + 1,
        };
        match self.failed {
            1 => Next::Again(Duration::ZERO, false),
            2 => Next::Again(Duration::from_millis(100), false),
            3 | 4 => Next::Again(Duration::from_millis(100), true),
            _ if !self.was_locked => Next::GiveUp,
            5 | 6 => Next::Again(Duration::from_secs(1), true),
            7 => Next::Old,
            _ => Next::Again(Duration::from_secs(5), true),
        }
    }
}

/// Whether the compositor has ended, and with it the session.
fn is_session_over() -> bool {
    let name = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    let place = match std::env::var_os("XDG_RUNTIME_DIR") {
        _ if Path::new(&name).is_absolute() => PathBuf::from(name),
        Some(folder) => Path::new(&folder).join(name),
        None => return true,
    };
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    let is_gone = |error: std::io::Error| matches!(error.kind(), ConnectionRefused | NotFound);
    // Not at the first sign: that would leave the lock without a guard.
    (0..3).all(|turn| {
        std::thread::sleep(Duration::from_millis(100 * turn));
        UnixStream::connect(&place).is_err_and(is_gone)
    })
}

/// The whole life of the guard. With `--adopt` a lock screen has lost its guard and has started this one, whose
/// input leads to it.
pub fn keep(words: &[String], input: OwnedFd, output: OwnedFd) -> Result<(), Box<dyn Error>> {
    // Whoever has started it ends, and with it perhaps the terminal.
    _ = rustix::process::setsid();
    _ = std::env::set_current_dir("/");
    let has = |name: &str| words.iter().any(|word| word == name);
    let is_free = has("--free");
    let mut is_saver = has("--saver");
    let mut front = Some(std::fs::File::from(output));
    let mut tries = Tries::default();
    let mut is_plain = false;
    if has("--adopt") {
        (tries.was_locked, front) = (true, None);
        let (is_open, ..) = follow(UnixStream::from(input), &mut front, None);
        if is_open {
            tell_open();
            return Ok(());
        }
    }
    loop {
        if is_session_over() {
            return Ok(());
        }
        let start = Instant::now();
        let began = begin(is_saver, is_free, is_plain);
        // Nobody opens without a password what has already gone wrong once.
        is_saver = false;
        let mut has_hung = false;
        let last = match began {
            Ok((link, pid)) => {
                let (is_open, last, hung) = follow(link, &mut front, Some(pid));
                has_hung = hung;
                if is_open {
                    tell_open();
                }
                if is_open || last == Some(TAKEN) {
                    return Ok(());
                }
                last
            }
            Err(error) => {
                eprintln!("the lock screen does not start: {error}");
                None
            }
        };
        tries.was_locked |= last == Some(LOCKED);
        if last == Some(IMPOSSIBLE) && !tries.was_locked {
            return Ok(());
        }
        match tries.next(start.elapsed(), has_hung) {
            Next::Again(pause, plain) => {
                is_plain = plain;
                std::thread::sleep(pause);
            }
            // It takes over the lock whose program is gone, and ends well only with the right password.
            Next::Old => {
                if old_lock(false) {
                    return Ok(());
                }
            }
            Next::GiveUp => {
                if let Some(mut front) = front.take() {
                    _ = front.write_all(&[IMPOSSIBLE]);
                }
                return Ok(());
            }
        }
    }
}

/// Starts a lock screen, with a link through which it speaks.
fn begin(is_saver: bool, is_free: bool, is_plain: bool) -> std::io::Result<(UnixStream, Pid)> {
    let (own, its) = UnixStream::pair()?;
    let mut command = Command::new("/proc/self/exe");
    command.arg("lock-screen").args(is_saver.then_some("--saver")).args(is_free.then_some("--free"));
    command.args(is_plain.then_some("--plain"));
    let child = command.stdin(Stdio::from(OwnedFd::from(its))).stdout(Stdio::null()).spawn()?;
    Ok((own, Pid::from_child(&child)))
}

/// Waits until a lock screen has ended, wakes it if somebody stops it, and passes on that it is locked. Says whether it
/// was opened, its last other word, and whether it was its own alarm that has ended it.
fn follow(link: UnixStream, front: &mut Option<std::fs::File>, pid: Option<Pid>) -> (bool, Option<u8>, bool) {
    let mut has_hung = false;
    let mut waiting = front.take();
    let reader = std::thread::spawn(move || {
        let (mut is_open, mut last) = (false, None);
        let mut word = [0];
        loop {
            let length = (&link).read(&mut word);
            match length.map(|length| (length, word[0])) {
                Ok((1, word @ (LOCKED | TAKEN | IMPOSSIBLE | OPENED))) => {
                    if word == OPENED {
                        is_open = true
                    } else {
                        last = Some(word)
                    }
                    if let Some(mut waiting) = waiting.take() {
                        _ = waiting.write_all(&[word]);
                    }
                }
                Ok((1, _)) => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                _ => break,
            }
        }
        (is_open, last, waiting)
    });
    if let Some(pid) = pid {
        let mut woken = 0;
        loop {
            match waitpid(Some(pid), WaitOptions::UNTRACED) {
                Ok(Some((_, status))) if status.stopped() => {
                    woken += 1;
                    // One that does not stay awake makes room for another.
                    let sign = if woken > 100 { Signal::KILL } else { Signal::CONT };
                    _ = kill_process(pid, sign);
                }
                Ok(Some((_, status))) => {
                    has_hung = status.terminating_signal() == Some(Signal::ALARM.as_raw());
                    break;
                }
                Err(rustix::io::Errno::INTR) | Ok(None) => {}
                Err(_) => break,
            }
        }
    }
    match reader.join() {
        Ok((is_open, last, waiting)) => {
            *front = waiting;
            (is_open, last, has_hung)
        }
        Err(_) => (false, None, has_hung),
    }
}

/// Gives a lock screen a new guard after the old one was ended.
pub fn adopt() -> std::io::Result<UnixStream> {
    let (own, its) = UnixStream::pair()?;
    let mut command = Command::new("/proc/self/exe");
    command.args(["lock-guard", "--adopt"]).stdin(Stdio::from(OwnedFd::from(its))).stdout(Stdio::null());
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_lock_screen_becomes_simpler_and_never_ends_for_good() {
        let quick = Duration::from_secs(1);
        let mut tries = Tries { was_locked: true, ..Default::default() };
        let all: Vec<Next> = (0..30).map(|_| tries.next(quick, false)).collect();
        assert_eq!(all[0], Next::Again(Duration::ZERO, false));
        assert!(all[2..6].iter().all(|next| matches!(next, Next::Again(_, true))));
        assert_eq!(all.iter().filter(|next| **next == Next::Old).count(), 1);
        assert!(!all.contains(&Next::GiveUp));
        // Tomorrow it is as good as new.
        assert_eq!(tries.next(LIFE, false), Next::Again(Duration::ZERO, false));
        // Before it has ever locked, another lock is better than to go on.
        let mut tries = Tries::default();
        assert!((0..5).any(|_| tries.next(quick, false) == Next::GiveUp));
    }

    #[test]
    fn one_that_hangs_again_and_again_becomes_simple() {
        // Each of them lives until its alarm, which is as long as one that works.
        let mut tries = Tries { was_locked: true, ..Default::default() };
        let is_simple = |next| matches!(next, Next::Again(_, true));
        assert!(!is_simple(tries.next(LIFE, true)) && is_simple(tries.next(LIFE, true)));
        // Whatever ends the simple one later, the usual one gets its chance again.
        assert!(!is_simple(tries.next(LIFE, false)));
    }

    #[test]
    fn only_an_account_without_a_password_is_open() {
        assert!(is_open_account("plum NP 2026-12-27 0 99999 7 -1\n"));
        for answer in
            ["plum P 2026-12-27 0 99999 7 -1", "plum L 2026-12-27", "", "passwd: Permission denied", "NP P x"]
        {
            assert!(!is_open_account(answer), "{answer}");
        }
    }

    #[test]
    fn the_guard_hears_who_opens_and_who_only_ends() {
        let hear = |words: &[u8]| {
            let (own, mut its) = UnixStream::pair().unwrap();
            its.write_all(words).unwrap();
            drop(its);
            let (is_open, last, _) = follow(own, &mut None, None);
            (is_open, last)
        };
        assert_eq!(hear(b""), (false, None));
        assert_eq!(hear(b"L"), (false, Some(LOCKED)));
        assert_eq!(hear(b"LO"), (true, Some(LOCKED)));
        assert_eq!(hear(b"D"), (false, Some(TAKEN)));
        assert_eq!(hear(b"L?x"), (false, Some(LOCKED)));
    }

    #[test]
    fn who_waits_hears_of_a_person_who_is_back_at_once() {
        // Without this word gtklock would lock again what a screensaver has just opened.
        let (own, mut its) = UnixStream::pair().unwrap();
        its.write_all(&[OPENED]).unwrap();
        drop(its);
        let (mut heard, front) = std::io::pipe().unwrap();
        let mut front = Some(std::fs::File::from(OwnedFd::from(front)));
        assert_eq!(follow(own, &mut front, None), (true, None, false));
        drop(front);
        let mut words = Vec::new();
        heard.read_to_end(&mut words).unwrap();
        assert_eq!(words, [OPENED]);
    }

    #[test]
    fn an_answer_that_does_not_come_means_that_there_is_a_password() {
        let says = |words: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", words]);
            says_open(command, Duration::from_millis(500))
        };
        assert!(says("echo plum NP"));
        let start = Instant::now();
        assert!(!says("sleep 5; echo plum NP") && start.elapsed() < Duration::from_secs(3));
        assert!(!says_open(Command::new("/nothing"), ANSWER));
    }
}
