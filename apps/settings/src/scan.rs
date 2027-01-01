//! Reads the code of a Wi-Fi network, from a camera or a picture. ZBar looks for it, and is only run when somebody asks.
//! There is a password in the code, so nothing of it is ever told elsewhere.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::forget;
use plumora_look::link::{Guard, NetId, Secret};

pub const CAMERA: &str = "zbarcam";
pub const PICTURE: &str = "zbarimg";
/// No code for a network is longer.
const LONGEST: u64 = 4096;
/// Without a picture of the page for so long nobody looks at it, and the camera goes off.
const UNSEEN: Duration = Duration::from_secs(4);
const SOON: Duration = Duration::from_millis(100);
/// In bytes, as Wi-Fi wants it.
const LONGEST_NAME: usize = 32;
const PASSWORD: std::ops::RangeInclusive<usize> = 8..=63;

/// A network out of a code.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub net: NetId,
    pub password: Option<Secret>,
    pub is_hidden: bool,
}

/// Why there is no network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The code is for something else.
    Other,
    /// It is not as it has to be.
    Broken,
    /// It needs an account.
    Company,
    /// WEP.
    Old,
    NoCode,
    /// The camera or the picture cannot be opened.
    Closed,
    /// Nothing came for a long time.
    Late,
}

/// One that looks for a code. The camera goes off with it.
pub struct Reader {
    shared: Arc<Mutex<Shared>>,
}

struct Shared {
    is_over: bool,
    seen: Instant,
    told: Option<Result<Found, Unread>>,
}

impl Reader {
    /// Looks through this camera.
    pub fn camera(device: &Path) -> Self {
        Self::new(CAMERA, &["--nodisplay"], device, Duration::from_secs(120))
    }

    pub fn picture(file: &Path) -> Self {
        Self::new(PICTURE, &[], file, Duration::from_secs(20))
    }

    fn new(program: &str, words: &[&str], of: &Path, patience: Duration) -> Self {
        let shared = Arc::new(Mutex::new(Shared { is_over: false, seen: Instant::now(), told: None }));
        let mut command = Command::new(program);
        // The bytes as they are, as it would only guess in which letters they are written.
        command.args(["--raw", "--quiet", "--oneshot", "-Sdisable", "-Sqrcode.enable", "-Sqrcode.binary"]);
        command.args(words).arg(of).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        // It would tell every code to all programs on the bus.
        for bus in ["DBUS_SYSTEM_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS"] {
            command.env(bus, "unix:path=/dev/null");
        }
        let kept = Arc::clone(&shared);
        thread::spawn(move || {
            let told = look(&mut command, &kept, patience);
            lock(&kept).told = Some(told);
        });
        Self { shared }
    }

    /// For each picture of the page. What was found is only told once.
    pub fn told(&self) -> Option<Result<Found, Unread>> {
        let mut shared = lock(&self.shared);
        shared.seen = Instant::now();
        shared.told.take()
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        lock(&self.shared).is_over = true;
    }
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn look(command: &mut Command, shared: &Mutex<Shared>, patience: Duration) -> Result<Found, Unread> {
    let mut child = command.spawn().map_err(|_| Unread::Closed)?;
    let out = child.stdout.take().ok_or(Unread::Closed)?;
    let (tell, hear) = channel();
    thread::spawn(move || {
        // Never more at once than it has room for, so that no part of a password stays behind.
        let mut bytes = Vec::with_capacity(LONGEST as usize);
        let is_read = out.take(LONGEST).read_to_end(&mut bytes).is_ok();
        let _ = tell.send(is_read.then_some(bytes));
    });
    let begun = Instant::now();
    let bytes = loop {
        match hear.recv_timeout(SOON) {
            Ok(bytes) => break bytes,
            Err(RecvTimeoutError::Disconnected) => break None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let is_unseen = {
            let shared = lock(shared);
            shared.is_over || shared.seen.elapsed() > UNSEEN
        };
        if is_unseen || begun.elapsed() > patience {
            end(&mut child);
            return Err(Unread::Late);
        }
    };
    let code = bytes.as_ref().is_none_or(Vec::is_empty).then(|| child.wait().ok()?.code()).flatten();
    end(&mut child);
    match bytes {
        Some(bytes) if !bytes.is_empty() => read(text(bytes)),
        // The number with which it says that it has found nothing.
        _ if code == Some(4) => Err(Unread::NoCode),
        _ => Err(Unread::Closed),
    }
}

fn end(child: &mut Child) {
    // It may have gone already.
    let _ = child.kill();
    let _ = child.wait();
}

/// Most write in UTF-8, and the old ones in Latin.
fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| {
        let mut bytes = error.into_bytes();
        let text = bytes.iter().copied().map(char::from).collect();
        bytes.fill(0);
        text
    })
}

fn read(code: String) -> Result<Found, Unread> {
    let found = parse(code.trim_end_matches(['\r', '\n']));
    forget(code);
    found
}

/// A code such as `WIFI:T:WPA;S:Home;P:a\;b;;`, whose parts come in any order.
pub fn parse(code: &str) -> Result<Found, Unread> {
    let rest = code.get(..5).filter(|begin| begin.eq_ignore_ascii_case("WIFI:")).map(|_| &code[5..]);
    let parts = parts(rest.ok_or(Unread::Other)?);
    let of = |name: &str| parts.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str());
    let name = of("S").ok_or(Unread::Broken)?;
    if !(1..=LONGEST_NAME).contains(&name.len()) {
        return Err(Unread::Broken);
    }
    let password = of("P").filter(|password| !password.is_empty());
    let kind = of("T").unwrap_or_default().to_ascii_uppercase();
    if kind.contains("EAP") || ["E", "PH2", "A", "I"].iter().any(|name| of(name).is_some_and(|is| !is.is_empty())) {
        return Err(Unread::Company);
    }
    let guard = match kind.as_str() {
        "WEP" => return Err(Unread::Old),
        "NOPASS" => Guard::Open,
        // Some leave it away.
        "" if password.is_none() => Guard::Open,
        "" | "SAE" => Guard::Password,
        kind if kind.starts_with("WPA") => Guard::Password,
        _ => return Err(Unread::Broken),
    };
    let password = password.filter(|_| guard == Guard::Password);
    // Only the newest kind lets in with any password. 64 signs are a key and no password.
    let is_right = |password: &str| match kind.as_str() {
        "SAE" | "WPA3" => password.len() <= 128,
        _ => {
            PASSWORD.contains(&password.len())
                || password.len() == 64 && password.bytes().all(|sign| sign.is_ascii_hexdigit())
        }
    };
    if guard == Guard::Password && !password.is_some_and(is_right) {
        return Err(Unread::Broken);
    }
    Ok(Found {
        net: NetId { name: name.as_bytes().to_vec(), guard },
        password: password.map(|password| Secret(password.into())),
        is_hidden: of("H").is_some_and(|is| is.eq_ignore_ascii_case("true")),
    })
}

/// Their names and what they are. A sign behind `\` only means itself.
fn parts(rest: &str) -> Vec<(String, String)> {
    let (mut all, mut signs) = (Vec::new(), rest.chars());
    loop {
        let name: String = signs.by_ref().take_while(|sign| *sign != ':').collect();
        // An empty part is the end.
        if name.is_empty() || name.contains(';') {
            return all;
        }
        let (mut value, mut is_quoted) = (String::with_capacity(128), [false; 2]);
        while let Some(sign) = signs.next() {
            match sign {
                ';' => break,
                '\\' => {
                    is_quoted[1] = false;
                    value.extend(signs.next());
                }
                sign => {
                    // Quotes around a name say that it is no number.
                    is_quoted[0] |= value.is_empty() && sign == '"';
                    is_quoted[1] = sign == '"' && !value.is_empty();
                    value.push(sign);
                }
            }
        }
        if is_quoted == [true; 2] {
            value = value[1..value.len() - 1].to_string();
        }
        all.push((name.trim().to_ascii_uppercase(), value));
    }
}

/// The cameras that there are, the first one first. Some have a second entry that gives no pictures.
pub fn cameras() -> Vec<PathBuf> {
    cameras_in(Path::new("/sys/class/video4linux"))
}

fn cameras_in(folder: &Path) -> Vec<PathBuf> {
    let named = |name: OsString| name.to_str()?.strip_prefix("video")?.parse::<u32>().ok();
    let numbers = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|entry| named(entry.file_name()));
    let is_first = |number: &u32| {
        let index = fs::read_to_string(folder.join(format!("video{number}/index")));
        index.map_or(true, |index| index.trim() == "0")
    };
    let mut all: Vec<u32> = numbers.filter(is_first).collect();
    all.sort_unstable();
    all.into_iter().map(|number| PathBuf::from(format!("/dev/video{number}"))).collect()
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
