//! Gives the chosen files to a browser in the same network, or takes some from it. It knows a secret address, and only
//! the files that were chosen: nothing that a browser says ever names one.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::names::disposition;
use crate::page::{Said, asks, offers, rules};
use crate::request::{Refused, Request, Way, head};
use crate::take::{Part, has_room};

const READS: Duration = Duration::from_secs(10);
const WRITES: Duration = Duration::from_secs(30);
/// So many at once are enough for a few phones.
const MOST: usize = 8;
/// So that the window does not draw for every piece.
const SOON: Duration = Duration::from_millis(150);
/// After the last file, as a few browsers ask once more.
const AFTER: Duration = Duration::from_secs(15);
const PIECE: usize = 64 << 10;

/// What it is there for.
pub enum Job {
    /// The files and their names.
    Gives(Vec<(PathBuf, String)>),
    /// Into this folder.
    Takes(PathBuf),
}

/// How it goes, for the window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    /// The file that is on its way now, how much of it is there, and how large it is.
    pub runs: Vec<(u64, String, u64, u64)>,
    /// The names of those that are through.
    pub done: Vec<String>,
    /// The last one that did not come through.
    pub failed: Option<String>,
    pub is_over: bool,
}

struct Shared {
    job: Job,
    given: Mutex<Vec<bool>>,
    said: Said,
    word: String,
    stand: Mutex<Stand>,
    until: Mutex<Instant>,
    earlier: Condvar,
    /// Files that are not whole yet, which go if nobody waits for them.
    parts: Mutex<Vec<PathBuf>>,
    near: Box<dyn Fn(Ipv4Addr) -> bool + Send + Sync>,
    tell: Box<dyn Fn() + Send + Sync>,
}

pub struct Server {
    place: SocketAddr,
    shared: Arc<Shared>,
}

fn lock<T>(is: &Mutex<T>) -> MutexGuard<'_, T> {
    is.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Letters that nobody can guess.
fn secret(count: usize) -> io::Result<String> {
    const SIGNS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut bytes = vec![0; count];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.into_iter().map(|byte| char::from(SIGNS[usize::from(byte & 31)])).collect())
}

impl Server {
    /// Begins at this address of the computer, and ends by itself after this time. `near` says who may come.
    pub fn start(
        job: Job,
        said: Said,
        own: Ipv4Addr,
        long: Duration,
        near: impl Fn(Ipv4Addr) -> bool + Send + Sync + 'static,
        tell: impl Fn() + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind((own, 0))?;
        let place = listener.local_addr()?;
        let count = if let Job::Gives(files) = &job { files.len() } else { 0 };
        let shared = Arc::new(Shared {
            job,
            said,
            given: Mutex::new(vec![false; count]),
            word: secret(26)?,
            stand: Mutex::default(),
            until: Mutex::new(Instant::now() + long),
            earlier: Condvar::new(),
            parts: Mutex::default(),
            near: Box::new(near),
            tell: Box::new(tell),
        });
        let (kept, clock) = (Arc::clone(&shared), Arc::clone(&shared));
        thread::Builder::new().name("door".into()).spawn(move || accept(&listener, &kept))?;
        thread::Builder::new().name("clock".into()).spawn(move || {
            clock.wait();
            lock(&clock.stand).is_over = true;
            // Whoever waits at the door wakes up, sees that it is over, and closes it.
            let _ = TcpStream::connect_timeout(&place, READS);
            (clock.tell)();
        })?;
        Ok(Self { place, shared })
    }

    pub fn address(&self) -> String {
        format!("http://{}/{}", self.place, self.shared.word)
    }

    pub fn port(&self) -> u16 {
        self.place.port()
    }

    pub fn stand(&self) -> Stand {
        lock(&self.shared.stand).clone()
    }

    #[cfg(test)]
    fn left(&self) -> Duration {
        lock(&self.shared.until).saturating_duration_since(Instant::now())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.shared.end_in(Duration::ZERO);
        // What was not whole yet is of no use.
        for part in lock(&self.shared.parts).drain(..) {
            let _ = fs::remove_file(part);
        }
    }
}

impl Shared {
    fn wait(&self) {
        let mut until = lock(&self.until);
        while let Some(left) = until.checked_duration_since(Instant::now()).filter(|left| !left.is_zero()) {
            until = self.earlier.wait_timeout(until, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn end_in(&self, long: Duration) {
        let mut until = lock(&self.until);
        *until = (*until).min(Instant::now() + long);
        self.earlier.notify_all();
    }

    /// Changes what the window shows.
    fn change(&self, change: impl FnOnce(&mut Stand)) {
        change(&mut lock(&self.stand));
        (self.tell)();
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    let guests = Arc::new(());
    for stream in listener.incoming() {
        if lock(&shared.stand).is_over {
            return;
        }
        let Ok(stream) = stream else {
            // Mostly there are too many open files for a moment.
            thread::sleep(SOON);
            continue;
        };
        let is_near = matches!(stream.peer_addr(), Ok(SocketAddr::V4(peer)) if (shared.near)(*peer.ip()));
        if !is_near || Arc::strong_count(&guests) > MOST {
            continue;
        }
        let (shared, guest) = (Arc::clone(shared), Arc::clone(&guests));
        // Without a thread nobody is served, and the browser says so.
        let _ = thread::Builder::new().name("guest".into()).spawn(move || {
            serve(stream, &shared);
            drop(guest);
        });
    }
}

fn serve(mut stream: TcpStream, shared: &Shared) {
    let is_set = stream.set_read_timeout(Some(READS)).and_then(|()| stream.set_write_timeout(Some(WRITES)));
    if is_set.is_err() {
        return;
    }
    let refused = match head(&mut stream).and_then(|(head, rest)| Ok((Request::read(&head, &shared.word)?, rest))) {
        Ok((request, rest)) => answer(&mut stream, &request, rest, shared).err(),
        Err(refused) => Some(refused),
    };
    if let Some(refused) = refused.filter(|refused| *refused != Refused::Gone) {
        let _ = small(&mut stream, refused as u16);
    }
    let _ = leave(&mut stream);
}

/// Waits until the other side has all of it and goes. Says whether it did.
fn leave(stream: &mut TcpStream) -> bool {
    if stream.shutdown(Shutdown::Write).is_err() {
        return false;
    }
    let begun = Instant::now();
    let mut rest = [0; 1024];
    while begun.elapsed() < READS {
        match stream.read(&mut rest) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

fn small(stream: &mut TcpStream, number: u16) -> io::Result<()> {
    lines(stream, number, &[("Content-Length", "0")])
}

fn lines(stream: &mut TcpStream, number: u16, more: &[(&str, &str)]) -> io::Result<()> {
    let word = match number {
        200 => "OK",
        201 => "Created",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        507 => "Insufficient Storage",
        _ => "Bad Request",
    };
    let mut text = format!(
        "HTTP/1.1 {number} {word}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n"
    );
    for (name, value) in more {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    stream.write_all(format!("{text}\r\n").as_bytes())
}

fn answer(stream: &mut TcpStream, request: &Request, rest: Vec<u8>, shared: &Shared) -> Result<(), Refused> {
    let is_head = request.way == Way::Head;
    match (&shared.job, request.way, request.rest.as_str()) {
        (_, Way::Get | Way::Head, "" | "/") => page(stream, shared, is_head).map_err(|_| Refused::Gone),
        (Job::Gives(files), Way::Get | Way::Head, rest) => {
            // Only the number of one that was chosen.
            let number = rest.strip_prefix('/').filter(|number| number.bytes().all(|sign| sign.is_ascii_digit()));
            let number = number.and_then(|number| number.parse::<usize>().ok()).ok_or(Refused::Nothing)?;
            let (path, name) = files.get(number).ok_or(Refused::Nothing)?;
            give(stream, shared, number, (path, name), is_head)
        }
        (Job::Takes(folder), Way::Put, "") => take(stream, shared, request, rest, folder),
        (_, Way::Put, _) => Err(Refused::NotSo),
        _ => Err(Refused::Nothing),
    }
}

fn page(stream: &mut TcpStream, shared: &Shared, is_head: bool) -> io::Result<()> {
    let once = secret(26)?;
    let text = match &shared.job {
        Job::Gives(files) => {
            let size = |path: &Path| fs::metadata(path).map(|is| is.len()).unwrap_or_default();
            let files: Vec<_> = files.iter().map(|(path, name)| (name.clone(), size(path))).collect();
            offers(&shared.said, &files, &shared.word, &once)
        }
        Job::Takes(_) => asks(&shared.said, &once),
    };
    let (long, rules) = (text.len().to_string(), rules(&once));
    let more = [
        ("Content-Type", "text/html; charset=utf-8"),
        ("Content-Length", long.as_str()),
        ("Content-Security-Policy", rules.as_str()),
    ];
    lines(stream, 200, &more)?;
    if is_head { Ok(()) } else { stream.write_all(text.as_bytes()) }
}

fn give(
    stream: &mut TcpStream,
    shared: &Shared,
    number: usize,
    (path, name): (&Path, &str),
    is_head: bool,
) -> Result<(), Refused> {
    // A pipe that has come to its place would wait for ever.
    let opened = fs::metadata(path).ok().filter(fs::Metadata::is_file).and_then(|_| File::open(path).ok());
    let long = opened.as_ref().and_then(|file| file.metadata().ok()).map(|is| is.len());
    let (Some(mut file), Some(long)) = (opened, long) else {
        shared.change(|stand| stand.failed = Some(name.into()));
        return Err(Refused::Nothing);
    };
    let (size, disposition) = (long.to_string(), disposition(name));
    let more = [
        ("Content-Type", "application/octet-stream"),
        ("Content-Length", size.as_str()),
        ("Content-Disposition", disposition.as_str()),
        ("Accept-Ranges", "none"),
    ];
    lines(stream, 200, &more).map_err(|_| Refused::Gone)?;
    if is_head {
        return Ok(());
    }
    let run = Run::new(shared, name, long);
    let is_through = copy(&mut file, stream, long, &run).is_ok() && leave(stream);
    run.end(is_through);
    if is_through {
        let mut given = lock(&shared.given);
        given[number] = true;
        if given.iter().all(|is| *is) {
            shared.end_in(AFTER);
        }
    }
    Err(Refused::Gone)
}

fn take(
    stream: &mut TcpStream,
    shared: &Shared,
    request: &Request,
    rest: Vec<u8>,
    folder: &Path,
) -> Result<(), Refused> {
    let Some(long) = request.long else { return small(stream, 411).map_err(|_| Refused::Gone) };
    if !has_room(folder, long) {
        shared.change(|stand| stand.failed = request.name.clone());
        return small(stream, 507).map_err(|_| Refused::Gone);
    }
    if request.waits {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").map_err(|_| Refused::Gone)?;
    }
    let name = crate::names::kept(request.name.as_deref().unwrap_or_default());
    let run = Run::new(shared, &name.to_string_lossy(), long);
    let kept = secret(8).and_then(|word| Part::new(folder, &word)).and_then(|mut part| {
        lock(&shared.parts).push(part.path().to_path_buf());
        let mut from = rest.as_slice().chain(&mut *stream);
        let kept = copy(&mut from, part.file(), long, &run).and_then(|()| part.keep(&name));
        lock(&shared.parts).retain(|known| known != part.path());
        kept
    });
    match kept {
        Ok(name) => {
            run.named(&name.to_string_lossy()).end(true);
            small(stream, 201).map_err(|_| Refused::Gone)
        }
        Err(error) => {
            run.end(false);
            // Nothing can be said to one that has gone.
            let is_ours = !matches!(error.kind(), ErrorKind::UnexpectedEof | ErrorKind::WouldBlock);
            if is_ours { small(stream, 500).map_err(|_| Refused::Gone) } else { Err(Refused::Gone) }
        }
    }
}

/// A file on its way, for the window.
struct Run<'a> {
    shared: &'a Shared,
    id: u64,
    name: String,
}

impl<'a> Run<'a> {
    fn new(shared: &'a Shared, name: &str, long: u64) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        shared.change(|stand| {
            stand.runs.push((id, name.into(), 0, long));
            stand.failed = None;
        });
        Self { shared, id, name: name.into() }
    }

    /// It may have got another name, as there was one already.
    fn named(self, name: &str) -> Self {
        Self { name: name.into(), ..self }
    }

    fn far(&self, done: u64) {
        self.shared.change(|stand| {
            if let Some(run) = stand.runs.iter_mut().find(|run| run.0 == self.id) {
                run.2 = done;
            }
        });
    }

    fn end(self, is_through: bool) {
        self.shared.change(|stand| {
            stand.runs.retain(|run| run.0 != self.id);
            if !is_through {
                stand.failed = Some(self.name);
            } else if !stand.done.contains(&self.name) {
                stand.done.push(self.name);
            }
        });
    }
}

/// Exactly so many bytes, or it has failed.
fn copy(from: &mut impl Read, to: &mut impl Write, long: u64, run: &Run<'_>) -> io::Result<()> {
    let (mut piece, mut done, mut told) = (vec![0; PIECE], 0, Instant::now());
    while done < long {
        let most = usize::try_from(long - done).unwrap_or(PIECE).min(PIECE);
        let count = match from.read(&mut piece[..most]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(count) => count,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        to.write_all(&piece[..count])?;
        done += count as u64;
        if told.elapsed() > SOON {
            told = Instant::now();
            run.far(done);
        }
    }
    to.flush()
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
