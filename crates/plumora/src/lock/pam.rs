//! Asks PAM whether somebody is who they say, in a process of its own: a module can wait for a finger, for
//! seconds after a wrong password, or crash. The screen hears of it through a pair of sockets.

use super::secret::{MOST, wipe};
use rustix::net::{RecvFlags, SendFlags, recv, send};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::os::fd::OwnedFd;
use std::path::Path;

/// What stands first in each message to the screen.
pub mod sign {
    /// A question whose answer nobody may see, the usual one for the password, and one that can be seen.
    pub const SECRET: u8 = b'S';
    pub const PASSWORD: u8 = b'P';
    pub const OPEN: u8 = b'V';
    pub const INFO: u8 = b'I';
    pub const ERROR: u8 = b'E';
    /// How it ended.
    pub const YES: u8 = b'Y';
    pub const NO: u8 = b'N';
    pub const EXPIRED: u8 = b'X';
}

/// Where the programs of the system are, before those that the person has put elsewhere.
pub const PATH: &str = "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// The longest message, with its sign.
pub const LONGEST: usize = 1024;

/// The files that say what PAM does, the best one first. An administrator can make the first one. The next two
/// have what is the same for all programs, on Fedora and Arch and on Debian, Ubuntu and openSUSE. The last one is there in
/// every distribution, but refuses everybody in the minutes before a planned end of the computer.
const SERVICES: [&str; 4] = ["plumora-lock", "system-auth", "common-auth", "login"];
const FOLDERS: [&str; 3] = ["/etc/pam.d", "/usr/lib/pam.d", "/usr/etc/pam.d"];

// The numbers of PAM on Linux.
const SUCCESS: c_int = 0;
const BUFFER: c_int = 5;
const DENIED: c_int = 6;
const WRONG: c_int = 7;
const EXPIRED: c_int = 13;
const NO_TALK: c_int = 19;
const SECRET: c_int = 1;
const OPEN: c_int = 2;
const ERROR: c_int = 3;
const INFO: c_int = 4;
const REFRESH: c_int = 0x10;
const MOST_MESSAGES: c_int = 32;

#[repr(C)]
struct Message {
    kind: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    code: c_int,
}

type Talk = extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int;

#[repr(C)]
struct Conversation {
    talk: Talk,
    data: *mut c_void,
}

type Handle = *mut c_void;

unsafe extern "C" {
    fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(memory: *mut c_void);
    fn setlocale(kind: c_int, locale: *const c_char) -> *mut c_char;
    fn dgettext(domain: *const c_char, text: *const c_char) -> *mut c_char;
    fn getpwuid(number: u32) -> *mut Entry;
}

/// The beginning of `struct passwd`, which is all that is read.
#[repr(C)]
struct Entry {
    name: *const c_char,
}

const NOW: c_int = 2;
const ALL: c_int = 6;

type Begin = unsafe extern "C" fn(*const c_char, *const c_char, *const Conversation, *mut Handle) -> c_int;
type Step = unsafe extern "C" fn(Handle, c_int) -> c_int;
type Explain = unsafe extern "C" fn(Handle, c_int) -> *const c_char;

struct Pam {
    start: Begin,
    ask: Step,
    account: Step,
    renew: Step,
    end: Step,
    explain: Explain,
}

impl Pam {
    fn open() -> Option<Self> {
        // SAFETY: the name is that of the library with this interface, which has not changed since it exists. It
        // is never closed.
        unsafe {
            let library = dlopen(c"libpam.so.0".as_ptr(), NOW);
            if library.is_null() {
                return None;
            }
            let find = |name: &CStr| {
                let found = dlsym(library, name.as_ptr());
                (!found.is_null()).then_some(found)
            };
            Some(Self {
                start: std::mem::transmute::<*mut c_void, Begin>(find(c"pam_start")?),
                ask: std::mem::transmute::<*mut c_void, Step>(find(c"pam_authenticate")?),
                account: std::mem::transmute::<*mut c_void, Step>(find(c"pam_acct_mgmt")?),
                renew: std::mem::transmute::<*mut c_void, Step>(find(c"pam_setcred")?),
                end: std::mem::transmute::<*mut c_void, Step>(find(c"pam_end")?),
                explain: std::mem::transmute::<*mut c_void, Explain>(find(c"pam_strerror")?),
            })
        }
    }
}

/// The name of the service to ask, if there is one.
fn service(is_there: impl Fn(&Path) -> bool) -> Option<&'static str> {
    let has = |name: &&str| FOLDERS.iter().any(|folder| is_there(&Path::new(folder).join(name)));
    SERVICES.into_iter().find(has)
}

/// In place of a file that only the administrator can read PAM takes `other`, and that may let everybody in.
fn can_read(path: &Path) -> bool {
    std::fs::File::open(path).and_then(|file| file.metadata()).is_ok_and(|about| about.is_file())
}

/// Where the rules for the account stand, if not in the service itself: `common-auth` has only those for the password.
fn accounts_of(service: &str) -> &str {
    if service == "common-auth" { "common-account" } else { service }
}

/// Whether the account keeps out somebody who has the right password. Debian and openSUSE say of an expired one only
/// that it is denied. A program for the login also denies because the computer is going to end, which counts for nobody
/// who is in already.
fn is_kept_out(result: c_int, service: &str) -> bool {
    result == EXPIRED || (matches!(result, DENIED | WRONG) && service != "login")
}

/// Whether a password can be checked on this computer.
pub fn is_there() -> bool {
    service(can_read).is_some() && Pam::open().is_some()
}

/// The name of whoever has started this. Not from the environment, which says what it likes.
pub fn person() -> Option<CString> {
    // SAFETY: the C library gives a record that stays until somebody asks again, which nobody does
    // meanwhile. Its first part is the name.
    unsafe {
        let entry = getpwuid(rustix::process::getuid().as_raw());
        let name = entry.as_ref()?.name;
        (!name.is_null()).then(|| CStr::from_ptr(name).to_owned())
    }
}

/// Tells the screen something. Without a screen there is nobody to open for.
fn tell(screen: &OwnedFd, sign: u8, text: &[u8]) -> bool {
    let mut message = vec![sign];
    message.extend(&text[..text.len().min(LONGEST - 1)]);
    send(screen, &message, SendFlags::NOSIGNAL).is_ok()
}

/// What PAM calls when one of its modules has something to say or to ask.
extern "C" fn talk(
    count: c_int,
    messages: *mut *const Message,
    answers: *mut *mut Response,
    data: *mut c_void,
) -> c_int {
    if !(1..=MOST_MESSAGES).contains(&count) || messages.is_null() || answers.is_null() || data.is_null() {
        return NO_TALK;
    }
    // SAFETY: `data` is the socket that `check` has given to `pam_start`, and lives longer than the talk.
    // PAM gives `count` places with a message each. The answers are made with the memory of the C library, as
    // PAM wants them, because it frees them.
    unsafe {
        let screen = &*data.cast::<OwnedFd>();
        let given = calloc(count as usize, size_of::<Response>()).cast::<Response>();
        if given.is_null() {
            return BUFFER;
        }
        for index in 0..count as usize {
            let message = *messages.add(index);
            let answer = message.as_ref().and_then(|message| {
                let text = if message.text.is_null() { c"" } else { CStr::from_ptr(message.text) };
                answer(screen, message.kind, text)
            });
            let Some(answer) = answer else {
                for index in 0..index {
                    let text = (*given.add(index)).text;
                    if !text.is_null() {
                        wipe(std::slice::from_raw_parts_mut(text.cast(), MOST + 2));
                        free(text.cast());
                    }
                }
                free(given.cast());
                return NO_TALK;
            };
            (*given.add(index)).text = answer;
        }
        *answers = given;
    }
    SUCCESS
}

/// The answer to one message: nothing at all if the screen is gone, and no text if none was asked for.
fn answer(screen: &OwnedFd, kind: c_int, text: &CStr) -> Option<*mut c_char> {
    let bytes = text.to_bytes();
    let sign = match kind {
        SECRET if is_usual(text) => sign::PASSWORD,
        SECRET => sign::SECRET,
        OPEN => sign::OPEN,
        ERROR | INFO => {
            let sign = if kind == ERROR { sign::ERROR } else { sign::INFO };
            return tell(screen, sign, bytes).then_some(std::ptr::null_mut());
        }
        _ => return None,
    };
    if !tell(screen, sign, bytes) {
        return None;
    }
    // SAFETY: the room is empty and one byte longer than what is received, so that a zero ends it. If nobody
    // takes it, it is given back here.
    unsafe {
        let room = calloc(MOST + 2, 1).cast::<u8>();
        if room.is_null() {
            return None;
        }
        let place = std::slice::from_raw_parts_mut(room, MOST + 1);
        loop {
            // An empty answer has its sign too: nothing at all means that the screen is gone.
            return match recv(screen, &mut *place, RecvFlags::empty()) {
                Ok((_, length @ 1..)) => {
                    place.copy_within(1..length, 0);
                    wipe(&mut place[length - 1..length]);
                    Some(room.cast())
                }
                Err(rustix::io::Errno::INTR) => continue,
                _ => {
                    free(room.cast());
                    None
                }
            };
        }
    }
}

/// Whether it is only the question for the password, in the language of the person.
fn is_usual(text: &CStr) -> bool {
    let usual = c"Password: ";
    // SAFETY: the library gives a text that stays, or the one that it got.
    let own = unsafe { CStr::from_ptr(dgettext(c"Linux-PAM".as_ptr(), usual.as_ptr())) };
    text == own || text == usual || text == c"Password:"
}

/// The whole life of this process. It says "yes" in one place.
pub fn check(screen: OwnedFd) {
    // Without a screen nobody would hear what a module that waits says in the end.
    _ = rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::KILL));
    // SAFETY: no other thread runs yet.
    unsafe { setlocale(ALL, c"".as_ptr()) };
    let result = ask(&screen);
    let (sign, text) = match &result {
        Ok(()) => (sign::YES, String::new()),
        Err((sign, text)) => (*sign, text.clone()),
    };
    if sign == sign::NO && !text.is_empty() {
        tell(&screen, sign::ERROR, text.as_bytes());
    }
    tell(&screen, sign, &[]);
}

fn ask(screen: &OwnedFd) -> Result<(), (u8, String)> {
    let no = |text: &str| (sign::NO, text.to_string());
    let pam = Pam::open().ok_or_else(|| no("libpam.so.0 is missing"))?;
    let service = service(can_read).ok_or_else(|| no("PAM has no service for this"))?;
    let accounts = accounts_of(service);
    let named = |name: &str| CString::new(name).map_err(|_| no("PAM"));
    let (service, other) = (named(service)?, named(accounts)?);
    let person = person().ok_or_else(|| no("this person is not known"))?;
    let conversation = Conversation { talk, data: std::ptr::from_ref(screen).cast_mut().cast() };
    let mut handle: Handle = std::ptr::null_mut();
    // SAFETY: all that PAM gets lives until `pam_end`, and nothing uses the handle after that.
    unsafe {
        let started = (pam.start)(service.as_ptr(), person.as_ptr(), &conversation, &mut handle);
        if started != SUCCESS || handle.is_null() {
            return Err(no("PAM does not start"));
        }
        let mut result = (pam.ask)(handle, 0);
        let answer = if result == SUCCESS {
            let account = if service == other {
                result = (pam.account)(handle, 0);
                result
            } else {
                let mut handle: Handle = std::ptr::null_mut();
                let started = (pam.start)(other.as_ptr(), person.as_ptr(), &conversation, &mut handle);
                if started == SUCCESS && !handle.is_null() {
                    let account = (pam.account)(handle, 0);
                    (pam.end)(handle, account);
                    account
                } else {
                    started
                }
            };
            if is_kept_out(account, accounts) {
                Err((sign::EXPIRED, String::new()))
            } else {
                // The person is logged in already. That a password is too old is for the next login.
                (pam.renew)(handle, REFRESH);
                Ok(())
            }
        } else {
            let text = (pam.explain)(handle, result);
            // That it was wrong is said in our own words, and "denied" says nothing more.
            let is_said = matches!(result, WRONG | DENIED) || text.is_null();
            let text = if is_said { c"" } else { CStr::from_ptr(text) };
            Err((sign::NO, text.to_string_lossy().into_owned()))
        };
        (pam.end)(handle, result);
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};

    fn pair() -> (OwnedFd, OwnedFd) {
        socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None).unwrap()
    }

    /// Lets PAM say or ask these things, and gives back its answers.
    fn say(screen: &OwnedFd, messages: &[(c_int, &CStr)]) -> (c_int, Vec<Option<Vec<u8>>>) {
        let messages: Vec<Message> =
            messages.iter().map(|(kind, text)| Message { kind: *kind, text: text.as_ptr() }).collect();
        let mut places: Vec<*const Message> = messages.iter().map(std::ptr::from_ref).collect();
        let mut answers = std::ptr::null_mut();
        let data = std::ptr::from_ref(screen).cast_mut().cast();
        let result = talk(places.len() as c_int, places.as_mut_ptr(), &mut answers, data);
        if result != SUCCESS {
            assert!(answers.is_null());
            return (result, Vec::new());
        }
        let read = |index: usize| {
            // SAFETY: as in PAM: there are as many answers as messages, and their texts end with a zero.
            unsafe {
                let text = (*answers.add(index)).text;
                (!text.is_null()).then(|| CStr::from_ptr(text).to_bytes().to_vec())
            }
        };
        (result, (0..places.len()).map(read).collect())
    }

    #[test]
    fn answers_reach_pam_as_they_were_typed() {
        let (own, screen) = pair();
        for answer in [&b".pl\xc3\xbcm "[..], b".", b".123456"] {
            send(&own, answer, SendFlags::empty()).unwrap();
        }
        let (result, answers) =
            say(&screen, &[(INFO, c"Hello"), (SECRET, c"Password: "), (SECRET, c"PIN:"), (OPEN, c"Code")]);
        assert_eq!(result, SUCCESS);
        let text = |text: &[u8]| Some(text.to_vec());
        assert_eq!(answers, [None, text(b"pl\xc3\xbcm "), text(b""), text(b"123456")]);
        let heard = || {
            let mut room = [0; LONGEST];
            let (_, length) = recv(&own, &mut room, RecvFlags::DONTWAIT).unwrap();
            room[..length].to_vec()
        };
        assert_eq!([heard(), heard()], [b"IHello".to_vec(), b"PPassword: ".to_vec()]);
        assert_eq!([heard(), heard()], [b"SPIN:".to_vec(), b"VCode".to_vec()]);
    }

    #[test]
    fn without_a_screen_there_is_no_answer() {
        let (own, screen) = pair();
        drop(own);
        assert_eq!(say(&screen, &[(SECRET, c"Password: ")]).0, NO_TALK);
        let (own, screen) = pair();
        send(&own, b".a", SendFlags::empty()).unwrap();
        assert_eq!(say(&screen, &[(99, c"?")]).0, NO_TALK);
        assert_eq!(say(&screen, &[]).0, NO_TALK);
    }

    #[test]
    fn a_long_answer_ends_with_a_zero() {
        let (own, screen) = pair();
        send(&own, &[b'a'; MOST + 100], SendFlags::empty()).unwrap();
        let (_, answers) = say(&screen, &[(SECRET, c"Password: ")]);
        assert_eq!(answers[0].as_ref().map(Vec::len), Some(MOST));
    }

    #[test]
    fn an_account_that_was_closed_stays_out() {
        assert_eq!(
            (accounts_of("common-auth"), accounts_of("system-auth")),
            ("common-account", "system-auth")
        );
        assert!([EXPIRED, DENIED, WRONG].iter().all(|result| is_kept_out(*result, "common-account")));
        // A password that is too old (12), or a server that does not answer (9), is no reason.
        assert!(![SUCCESS, 12, 9].iter().any(|result| is_kept_out(*result, "system-auth")));
        assert!(is_kept_out(EXPIRED, "login") && !is_kept_out(WRONG, "login"));
    }

    #[test]
    fn only_a_file_that_can_be_read_has_rules() {
        assert!(can_read(Path::new("/etc/passwd")));
        assert!(!["/etc", "/etc/nothing"].iter().any(|path| can_read(Path::new(path))));
    }

    #[test]
    fn our_own_service_goes_first() {
        let there =
            |files: &'static [&str]| service(move |path| files.iter().any(|file| path == Path::new(file)));
        assert_eq!(there(&["/etc/pam.d/login", "/usr/lib/pam.d/plumora-lock"]), Some("plumora-lock"));
        assert_eq!(there(&["/etc/pam.d/common-auth", "/usr/lib/pam.d/login"]), Some("common-auth"));
        assert_eq!(there(&["/usr/lib/pam.d/login"]), Some("login"));
        // That one refuses everybody.
        assert_eq!(there(&["/etc/pam.d/other"]), None);
    }
}
