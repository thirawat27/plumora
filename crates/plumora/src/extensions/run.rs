//! An extension while it runs: its program in a room of `undora contain`, a thread that reads what it says, and
//! one that tells it what happens. Nobody who draws ever waits for it.

use super::manifest::{FOLDERS, Right};
use super::talk::{LINE, Said};
use crate::shell::Shell;
use crate::worker::Voice;
use rustix::fs::{Mode, OFlags, ResolveFlags};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// So many lines and bytes in a second are read, and this many times as much at once.
const LINES: f32 = 10.0;
const BYTES: f32 = 256.0 * 1024.0;
const AT_ONCE: f32 = 4.0;
/// Whoever says more than that for so long without a rest will not stop.
const PATIENCE: Duration = Duration::from_secs(20);
/// So many lines may make no sense.
const NONSENSE: u32 = 20;
/// What waits to be told. A program that does not listen for `PATIENCE` hangs.
const WAITING: usize = 32;
/// Between the end of its input and the end of its room.
const FAREWELL: Duration = Duration::from_millis(1500);
/// What `undora contain --extension` ends with when there is no room.
const NO_ROOM: i32 = 125;
/// So long a program for files may work.
const LONGEST: Duration = Duration::from_secs(120);

/// Why one has ended.
#[derive(Clone, Debug, PartialEq)]
pub enum End {
    /// It was asked to, or its work was done.
    Done,
    /// Its program has ended with an error; what it said last about that.
    Failed(String),
    /// There is no closed room, or it cannot be started.
    NoRoom(String),
    TooMuch,
    Nonsense,
    Hangs,
    /// It took more of the computer than is good.
    Costly,
}

/// What it is started with.
pub struct Order {
    pub id: String,
    pub folder: PathBuf,
    pub data: PathBuf,
    pub run: Vec<String>,
    pub rights: Vec<Right>,
    /// Files that it may read, for an action of the person.
    pub files: Vec<PathBuf>,
    /// The first line that it hears.
    pub hello: Value,
}

impl Order {
    /// The words for `undora`.
    fn words(&self) -> Result<Vec<std::ffi::OsString>, String> {
        let mut words: Vec<std::ffi::OsString> = vec!["contain".into(), "--extension".into()];
        words.extend([self.id.clone().into(), self.folder.clone().into(), self.data.clone().into()]);
        for right in &self.rights {
            match right {
                Right::Network => words.push("--net".into()),
                Right::Read(name) => {
                    // A person without such a folder has nothing in it.
                    if let Some(folder) = folder_of(name).filter(|folder| folder.is_dir()) {
                        words.extend(["--read".into(), name.trim_start_matches("~/").into(), folder.into()]);
                    }
                }
                _ => {}
            }
        }
        for (index, file) in self.files.iter().enumerate() {
            let name = file.file_name().ok_or("this file has no name")?;
            let mut place = std::ffi::OsString::from(format!("{index}/"));
            place.push(name);
            words.extend(["--file".into(), place, file.into()]);
        }
        words.push("--".into());
        words.extend(self.run.iter().map(Into::into));
        Ok(words)
    }
}

/// Where a folder of the person is.
pub fn folder_of(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if let Some(rest) = name.strip_prefix("~/") {
        return Some(home.join(rest));
    }
    FOLDERS.contains(&name).then_some(())?;
    let answer =
        crate::system::ask(&["xdg-user-dir", &name.to_uppercase().replace("DOWNLOADS", "DOWNLOAD")])?;
    let folder = PathBuf::from(answer.trim());
    // Without a folder of that kind the answer is the home folder.
    (folder.is_absolute() && folder.components().ne(home.components())).then_some(folder)
}

/// Opens a file below a folder, with no way out of it: neither `..` nor a link leads anywhere.
pub fn read_inside(folder: &Path, name: &str, most: u64) -> std::io::Result<Vec<u8>> {
    let root = std::fs::File::open(folder)?;
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let ways = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
    let file = std::fs::File::from(rustix::fs::openat2(&root, name, flags, Mode::empty(), ways)?);
    let about = file.metadata()?;
    // A pipe would never end.
    if !about.is_file() || about.len() > most {
        return Err(std::io::Error::other("this is no file, or too large"));
    }
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Its first process, as long as it runs.
type Room = Arc<Mutex<Option<Child>>>;

/// The other end of an extension that runs.
pub struct Running {
    /// Another one each time that it starts.
    pub number: u64,
    ear: Option<SyncSender<String>>,
    child: Room,
    /// Since when it takes nothing any more.
    deaf: Option<Instant>,
}

fn open<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(|error| error.into_inner())
}

/// Starts it. What it says goes to `hear` on the thread that draws, and so does its end.
pub fn start(order: Order, number: u64, voice: Voice, hear: fn(&mut Shell, u64, &str, Heard)) -> Running {
    let child = Arc::new(Mutex::new(None));
    let (ear, told) = sync_channel(WAITING);
    // There is room for it: nothing was told yet.
    _ = ear.try_send(order.hello.to_string());
    let own = child.clone();
    // The kernel ends the room with the thread that has started it, so that one stays until its end.
    std::thread::spawn(move || {
        let id = order.id.clone();
        let tell = |heard: Heard| {
            let id = id.clone();
            voice.tell(move |shell| hear(shell, number, &id, heard));
        };
        let end = listen(order, told, &own, &tell);
        tell(Heard::End(end));
    });
    Running { number, ear: Some(ear), child, deaf: None }
}

pub enum Heard {
    Said(Said),
    End(End),
}

impl Running {
    /// Tells it something. Whether it still listens.
    pub fn tell(&mut self, event: &Value) -> bool {
        let Some(ear) = &self.ear else { return true };
        match ear.try_send(event.to_string()) {
            Ok(()) => self.deaf = None,
            Err(TrySendError::Full(_)) => {
                return self.deaf.get_or_insert_with(Instant::now).elapsed() < PATIENCE;
            }
            // Its end is on the way.
            Err(TrySendError::Disconnected(_)) => {}
        }
        true
    }

    /// Lets it finish what it does, and ends it after a moment, whatever it does.
    pub fn stop(&mut self) {
        self.ear = None;
        let child = self.child.clone();
        std::thread::spawn(move || {
            std::thread::sleep(FAREWELL);
            kill(&child);
        });
    }

    /// Nothing more is told: it does its work, and ends by itself.
    pub fn close(&mut self) {
        self.ear = None;
    }

    /// Ends it at once.
    pub fn end(&mut self) {
        self.ear = None;
        kill(&self.child);
    }

    /// Its first process, from which the others come.
    pub fn process(&self) -> Option<u32> {
        open(&self.child).as_ref().map(Child::id)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if self.ear.is_some() {
            self.stop();
        }
    }
}

fn kill(child: &Mutex<Option<Child>>) {
    if let Some(child) = open(child).as_mut() {
        _ = child.kill();
    }
}

/// Reads until its end.
fn listen(order: Order, told: Receiver<String>, own: &Room, tell: &dyn Fn(Heard)) -> End {
    let words = order.words().and_then(|words| {
        std::fs::create_dir_all(&order.data).map_err(|error| format!("{}: {error}", order.data.display()))?;
        Ok(words)
    });
    let words = match words {
        Ok(words) => words,
        Err(error) => return End::NoRoom(error),
    };
    let mut command = Command::new("undora");
    command.args(words).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return End::NoRoom(format!("undora: {error}")),
    };
    let (input, output, errors) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    *open(own) = Some(child);
    std::thread::spawn(move || {
        let Some(mut input) = input else { return };
        for line in told {
            if input.write_all(line.as_bytes()).and_then(|()| input.write_all(b"\n")).is_err() {
                return;
            }
        }
    });
    let last = Arc::new(Mutex::new(String::new()));
    let words = last.clone();
    let complaints = std::thread::spawn(move || {
        let Some(errors) = errors else { return };
        let mut errors = BufReader::new(errors);
        let mut line = Vec::new();
        while errors.by_ref().take(4096).read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
            let text = super::talk::clean(&String::from_utf8_lossy(&line), 300);
            if !text.is_empty() {
                *open(&words) = text;
            }
            line.clear();
        }
    });
    if !order.files.is_empty() {
        let child = Arc::downgrade(own);
        std::thread::spawn(move || {
            std::thread::sleep(LONGEST);
            _ = child.upgrade().map(|child| kill(&child));
        });
    }
    let end = output.and_then(|output| hear(BufReader::new(output), tell));
    let status = last_words(own, end.is_some());
    if let Some(end) = end {
        eprintln!("the extension {} was ended: {end:?}", order.id);
        return end;
    }
    _ = complaints.join();
    let words = std::mem::take(&mut *open(&last));
    match status {
        Some(status) if status.code() == Some(NO_ROOM) => End::NoRoom(words),
        Some(status) if !status.success() => End::Failed(words),
        // It has closed its output, and nobody can hear it any more.
        _ => End::Done,
    }
}

/// How it has ended by itself, for which it has a moment. Whatever is left of it is ended.
fn last_words(own: &Room, is_bad: bool) -> Option<ExitStatus> {
    let mut child = open(own).take()?;
    for _ in 0..if is_bad { 0 } else { 20 } {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    _ = child.kill();
    _ = child.wait();
    None
}

/// Reads line by line, and not faster than is good for everybody else: a program that says more waits.
fn hear(mut output: impl BufRead, tell: &dyn Fn(Heard)) -> Option<End> {
    let (mut budget, mut nonsense) = (Budget::new(Instant::now()), 0);
    loop {
        let mut line = Vec::new();
        match output.by_ref().take(LINE as u64 + 1).read_until(b'\n', &mut line) {
            Ok(0) => return None,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
            Ok(_) => {}
        }
        if line.len() > LINE {
            return Some(End::TooMuch);
        }
        let rest = budget.take(line.len(), Instant::now());
        if budget.is_endless() {
            return Some(End::TooMuch);
        }
        std::thread::sleep(rest);
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let said = Said::read(&line);
        if said == Said::Nonsense {
            nonsense += 1;
            if nonsense == NONSENSE {
                return Some(End::Nonsense);
            }
        }
        tell(Heard::Said(said));
    }
}

/// How much may be said: it fills with the time.
struct Budget {
    lines: f32,
    bytes: f32,
    then: Instant,
    /// How long it was empty without a rest.
    busy: Duration,
}

impl Budget {
    fn new(now: Instant) -> Self {
        Self { lines: LINES * AT_ONCE, bytes: BYTES * AT_ONCE, then: now, busy: Duration::ZERO }
    }

    /// How long a line of so many bytes has to wait.
    fn take(&mut self, bytes: usize, now: Instant) -> Duration {
        let time = now.saturating_duration_since(self.then).as_secs_f32();
        self.then = now;
        self.lines = (self.lines + time * LINES).min(LINES * AT_ONCE) - 1.0;
        self.bytes = (self.bytes + time * BYTES).min(BYTES * AT_ONCE) - bytes as f32;
        let wait = (-self.lines / LINES).max(-self.bytes / BYTES).max(0.0);
        let wait = Duration::from_secs_f32(wait);
        if wait.is_zero() {
            self.busy = Duration::ZERO;
        } else {
            self.busy += wait;
        }
        wait
    }

    fn is_endless(&self) -> bool {
        self.busy > PATIENCE
    }
}

// ---- What it costs

/// The memory in bytes, and the time of the processor so far, of a process and all that come from it.
pub fn cost(process: u32) -> (u64, Duration) {
    let (page, ticks) = (rustix::param::page_size() as u64, rustix::param::clock_ticks_per_second());
    let (mut all, mut index) = (vec![process], 0);
    let (mut memory, mut time) = (0, 0);
    // The room allows fewer than this.
    while index < all.len() && index < 200 {
        let folder = PathBuf::from(format!("/proc/{}", all[index]));
        index += 1;
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        memory += own_pages(&read("statm")) * page;
        time += ticks_of(&read("stat"));
        for task in folder.join("task").read_dir().into_iter().flatten().flatten() {
            let children = std::fs::read_to_string(task.path().join("children")).unwrap_or_default();
            all.extend(children.split_whitespace().filter_map(|number| number.parse::<u32>().ok()));
        }
    }
    (memory, Duration::from_millis(time * 1000 / ticks.max(1)))
}

/// How large all files in a folder are. It stops where it is more than `most`, or where nobody can count them.
pub fn size_of(folder: &Path, most: u64) -> u64 {
    let (mut folders, mut size, mut count) = (vec![folder.to_path_buf()], 0, 0);
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir().into_iter().flatten().flatten() {
            // This does not follow links.
            let Ok(about) = entry.metadata() else { continue };
            count += 1;
            // Every file takes a block, also an empty one.
            size += about.len().max(4096);
            if size > most || count > 20_000 {
                return most + 1;
            }
            if about.is_dir() {
                folders.push(entry.path());
            }
        }
    }
    size
}

/// What belongs to this one alone: files such as the C library are there for everybody.
fn own_pages(statm: &str) -> u64 {
    let mut numbers = statm.split(' ').skip(1).map(|number| number.parse::<u64>().unwrap_or(0));
    let (all, shared) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
    all.saturating_sub(shared)
}

/// For itself and in the kernel, with that of children that have ended.
fn ticks_of(stat: &str) -> u64 {
    // The name before that can have spaces and brackets.
    let rest = stat.rsplit_once(") ").map_or("", |(_, rest)| rest);
    rest.split(' ').skip(11).take(4).filter_map(|number| number.parse::<u64>().ok()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn heard(output: &[u8]) -> (Vec<Said>, Option<End>) {
        let all = RefCell::new(Vec::new());
        let end = hear(output, &|heard| {
            if let Heard::Said(said) = heard {
                all.borrow_mut().push(said);
            }
        });
        (all.into_inner(), end)
    }

    #[test]
    fn a_line_without_an_end_ends_it() {
        assert_eq!(heard(&vec![b'x'; LINE * 3]).1, Some(End::TooMuch));
        // One that dies in the middle of a line has said nothing there.
        let (all, end) = heard(b"{\"plumora\":1}\n\n{\"type\":\"ba");
        assert_eq!((all.len(), end), (2, None));
        assert_eq!(all, [Said::Hello(1), Said::Nonsense]);
        assert_eq!(heard(&b"what?\n".repeat(30)).1, Some(End::Nonsense));
    }

    #[test]
    fn a_flood_waits_and_then_ends() {
        let mut now = Instant::now();
        let mut budget = Budget::new(now);
        // Many at once are fine.
        assert!((0..40).all(|_| budget.take(100, now).is_zero()));
        let mut count = 0;
        while !budget.is_endless() {
            now += budget.take(100, now);
            count += 1;
            assert!(count < 1000);
        }
        // It was never faster than that.
        assert!(count as f32 >= LINES * PATIENCE.as_secs_f32() * 0.9, "{count}");
        // One that says something every second can do so for ever.
        let mut budget = Budget::new(now);
        for _ in 0..10_000 {
            now += Duration::from_secs(1);
            assert!(budget.take(60_000, now).is_zero());
        }
        assert!(!budget.is_endless());
    }

    #[test]
    fn a_file_outside_is_not_reached() {
        let folder = std::env::temp_dir().join(format!("plumora-inside-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("own/below")).unwrap();
        std::fs::write(folder.join("own/below/a.txt"), "a").unwrap();
        std::fs::write(folder.join("secret"), "s").unwrap();
        std::os::unix::fs::symlink("../secret", folder.join("own/link")).unwrap();
        std::os::unix::fs::symlink("..", folder.join("own/up")).unwrap();
        let read = |name: &str| read_inside(&folder.join("own"), name, 10);
        assert_eq!(read("below/a.txt").unwrap(), b"a");
        let outside = folder.join("secret");
        for name in
            ["../secret", "link", "up/secret", "below/../../secret", "", ".", outside.to_str().unwrap()]
        {
            assert!(read(name).is_err(), "{name}");
        }
        std::fs::write(folder.join("own/large"), "01234567890").unwrap();
        assert!(read("large").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_cost_is_that_of_all_children() {
        assert_eq!(ticks_of("12 (a) b) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15"), 11 + 12 + 13 + 14);
        assert_eq!((ticks_of(""), own_pages(""), own_pages("9 5 3 1 0 2 0")), (0, 0, 2));
        let (memory, _) = cost(std::process::id());
        assert!(memory > 100_000);
        assert_eq!(cost(u32::MAX), (0, Duration::ZERO));
    }
}
