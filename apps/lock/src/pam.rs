//! PAM, which knows how somebody shows who they are on this computer. It is loaded as the program runs, so that Plumora
//! also starts where there is none.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;

/// The first of these that the computer has says what is asked for. The administrator can write the first one, and the
/// others are there on every distribution with PAM.
const SERVICES: [&str; 6] = ["plumora-lock", "login", "system-login", "system-auth", "password-auth", "common-auth"];
/// Ours for fingers alone, and the module that knows them.
const FINGER: &str = "plumora-finger";
/// Ours for security keys alone.
const KEY: &str = "plumora-key";
const FINGERS: &str = "pam_fprintd";
const FOLDERS: [&str; 3] = ["/etc/pam.d", "/usr/lib/pam.d", "/usr/share/pam.d"];

const SUCCESS: c_int = 0;
const NO_CONVERSATION: c_int = 19;
/// It cannot check anything: a part of it is missing, or may not read what it needs.
const BROKEN: [c_int; 8] = [1, 2, 3, 4, 5, 9, 26, 28];
/// The tickets of a company count from now on again.
const REFRESH: c_int = 0x10;

const ASKS_SECRET: c_int = 1;
const ASKS: c_int = 2;
const FAILS: c_int = 3;

#[repr(C)]
struct Message {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct Response {
    text: *mut c_char,
    /// Nobody uses it.
    code: c_int,
}

#[repr(C)]
struct Conversation {
    hear: unsafe extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int,
    data: *mut c_void,
}

type Start = unsafe extern "C" fn(*const c_char, *const c_char, *const Conversation, *mut *mut c_void) -> c_int;
type StartIn =
    unsafe extern "C" fn(*const c_char, *const c_char, *const Conversation, *const c_char, *mut *mut c_void) -> c_int;
type Does = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type Says = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;

/// What PAM has to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// It waits for an answer.
    Asks { text: String, is_secret: bool },
    /// Such as "Place your finger on the reader".
    Tells(String),
    /// Such as that it was another finger.
    Fails(String),
}

/// Whoever hears it gives an answer, or nothing to give up.
type Talk<'a> = &'a mut dyn FnMut(Line) -> Option<String>;

pub struct Pam {
    service: &'static str,
    start: Start,
    /// The folder with the service, where it is ours.
    own: Option<(CString, StartIn)>,
    authenticate: Does,
    credentials: Does,
    end: Does,
    says: Says,
}

impl Pam {
    /// It stays loaded as long as the process.
    pub fn load() -> Result<Self, String> {
        Self::with(service().ok_or("PAM is not set up on this computer")?, None)
    }

    /// For nothing but a finger.
    pub fn for_finger() -> Result<Self, String> {
        Self::own(FINGER)
    }

    /// For nothing but a security key.
    pub fn for_key() -> Result<Self, String> {
        Self::own(KEY)
    }

    fn own(service: &'static str) -> Result<Self, String> {
        Self::with(service, Some(&plumora_base::prefix().join("share/plumora/pam")))
    }

    fn with(service: &'static str, own: Option<&Path>) -> Result<Self, String> {
        // SAFETY: the name ends with a zero, and nothing is called here but what libraries do as they are loaded.
        let library = unsafe { libc::dlopen(c"libpam.so.0".as_ptr(), libc::RTLD_NOW) };
        if library.is_null() {
            return Err("this computer has no libpam.so.0".to_string());
        }
        let find = |name: &CStr| {
            // SAFETY: the library is loaded and stays so.
            let place = unsafe { libc::dlsym(library, name.as_ptr()) };
            if place.is_null() { Err(format!("libpam.so.0 has no {}", name.to_string_lossy())) } else { Ok(place) }
        };
        let own = own.map(|folder| -> Result<_, String> {
            let folder = CString::new(folder.as_os_str().as_bytes()).map_err(|error| error.to_string())?;
            // SAFETY: this is the type that `pam_appl.h` has for this name.
            Ok((folder, unsafe { std::mem::transmute::<*mut c_void, StartIn>(find(c"pam_start_confdir")?) }))
        });
        let own = own.transpose()?;
        // SAFETY: these are the types that `pam_appl.h` has for these names, the same since the first version.
        unsafe {
            Ok(Self {
                own,
                service,
                start: std::mem::transmute::<*mut c_void, Start>(find(c"pam_start")?),
                authenticate: std::mem::transmute::<*mut c_void, Does>(find(c"pam_authenticate")?),
                credentials: std::mem::transmute::<*mut c_void, Does>(find(c"pam_setcred")?),
                end: std::mem::transmute::<*mut c_void, Does>(find(c"pam_end")?),
                says: std::mem::transmute::<*mut c_void, Says>(find(c"pam_strerror")?),
            })
        }
    }

    /// Whether this is the user, or why nobody can say it.
    pub fn check(&self, login: &str, mut talk: Talk) -> Result<bool, String> {
        let word = |text: &str| CString::new(text).map_err(|error| error.to_string());
        let (service, login) = (word(self.service)?, word(login)?);
        let conversation = Conversation { hear, data: (&raw mut talk).cast() };
        let mut handle = null_mut();
        // SAFETY: the words and the conversation live until `pam_end`, which comes before this returns, and so does
        // `talk`, to which its data points. Nothing uses the handle after it.
        unsafe {
            let (name, login, conversation) = (service.as_ptr(), login.as_ptr(), &raw const conversation);
            let begun = match &self.own {
                None => (self.start)(name, login, conversation, &raw mut handle),
                Some((folder, start)) => start(name, login, conversation, folder.as_ptr(), &raw mut handle),
            };
            if begun != SUCCESS {
                return Err(format!("PAM does not begin: {begun}"));
            }
            let done = (self.authenticate)(handle, 0);
            if done == SUCCESS {
                // It has been said who this is, whatever comes of the tickets.
                (self.credentials)(handle, REFRESH);
            }
            let why = (self.says)(handle, done);
            let why = if why.is_null() { String::new() } else { CStr::from_ptr(why).to_string_lossy().into_owned() };
            (self.end)(handle, done);
            if BROKEN.contains(&done) { Err(why) } else { Ok(done == SUCCESS) }
        }
    }
}

fn service() -> Option<&'static str> {
    let is_there = |name: &&&str| FOLDERS.iter().any(|folder| Path::new(folder).join(name).is_file());
    SERVICES.iter().find(is_there).copied()
}

/// Whether somebody has set up this computer so that a finger is enough.
pub fn takes_fingers() -> bool {
    let read = |name: &str| FOLDERS.iter().find_map(|folder| fs::read_to_string(Path::new(folder).join(name)).ok());
    service().is_some_and(|service| names_fingers(service, &read, 0))
}

/// A service can also have the lines of others.
fn names_fingers(service: &str, read: &dyn Fn(&str) -> Option<String>, depth: u32) -> bool {
    const DEEPEST: u32 = 8;
    let Some(text) = read(service).filter(|_| depth < DEEPEST) else { return false };
    text.lines().any(|line| {
        let words: Vec<&str> = line.split('#').next().unwrap_or_default().split_whitespace().collect();
        match *words.as_slice() {
            ["@include", other] => names_fingers(other, read, depth + 1),
            ["auth" | "-auth", "include" | "substack", other, ..] => names_fingers(other, read, depth + 1),
            ["auth" | "-auth", ref rest @ ..] => rest.iter().any(|word| word.contains(FINGERS)),
            _ => false,
        }
    })
}

/// What PAM calls. The answers have to be from `malloc`, because it frees them.
///
/// # Safety
/// As `pam_conv(3)` says it: `messages` are `count` pointers to messages, and `data` is the one of the conversation.
unsafe extern "C" fn hear(
    count: c_int,
    messages: *mut *const Message,
    answers: *mut *mut Response,
    data: *mut c_void,
) -> c_int {
    let count = usize::try_from(count).unwrap_or_default();
    // SAFETY: PAM gives what is said above, and the data is the `talk` of `Pam::check`, which waits for this.
    unsafe {
        let talk = &mut *data.cast::<Talk>();
        let all = libc::calloc(count.max(1), size_of::<Response>()).cast::<Response>();
        if all.is_null() {
            return NO_CONVERSATION;
        }
        for place in 0..count {
            let message = &**messages.add(place);
            let text = if message.text.is_null() { c"" } else { CStr::from_ptr(message.text) };
            let text = text.to_string_lossy().into_owned();
            let is_secret = message.style == ASKS_SECRET;
            if !is_secret && message.style != ASKS {
                talk(if message.style == FAILS { Line::Fails(text) } else { Line::Tells(text) });
                continue;
            }
            let answer = talk(Line::Asks { text, is_secret }).and_then(copied);
            let Some(answer) = answer else {
                (0..place).for_each(|place| erase((*all.add(place)).text));
                libc::free(all.cast());
                return NO_CONVERSATION;
            };
            (*all.add(place)).text = answer;
        }
        *answers = all;
    }
    SUCCESS
}

/// For C, and nothing of it stays here.
fn copied(answer: String) -> Option<*mut c_char> {
    let is_text = !answer.contains('\0');
    // SAFETY: there is room for all of it and a zero, which `calloc` has written.
    let copy = unsafe {
        let copy = libc::calloc(answer.len() + 1, 1).cast::<c_char>();
        if is_text && !copy.is_null() {
            copy.copy_from_nonoverlapping(answer.as_ptr().cast(), answer.len());
        }
        copy
    };
    plumora_base::forget(answer);
    (is_text && !copy.is_null()).then_some(copy)
}

/// # Safety
/// It is nothing, or one of [`copied`] that nobody else has.
unsafe fn erase(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: it ends with a zero, and is not used after this.
        unsafe {
            text.write_bytes(0, libc::strlen(text));
            std::hint::black_box(text);
            libc::free(text.cast());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{CStr, CString};
    use std::ptr::null_mut;

    use super::{
        ASKS, ASKS_SECRET, Conversation, Line, Message, NO_CONVERSATION, SUCCESS, Talk, erase, hear, names_fingers,
    };

    /// Asks as PAM does, and says what it gets.
    fn asks(messages: &[(i32, &str)], mut talk: Talk) -> Result<Vec<Option<String>>, i32> {
        let texts: Vec<CString> = messages.iter().map(|(_, text)| CString::new(*text).unwrap()).collect();
        let all: Vec<Message> = std::iter::zip(messages, &texts)
            .map(|((style, _), text)| Message { style: *style, text: text.as_ptr() })
            .collect();
        let mut places: Vec<*const Message> = all.iter().map(std::ptr::from_ref).collect();
        let conversation = Conversation { hear, data: (&raw mut talk).cast() };
        let mut answers = null_mut();
        // SAFETY: as PAM would do it.
        unsafe {
            let count = messages.len() as i32;
            let done = (conversation.hear)(count, places.as_mut_ptr(), &raw mut answers, conversation.data);
            if done != SUCCESS {
                return Err(done);
            }
            let mut said = Vec::new();
            for place in 0..messages.len() {
                let text = (*answers.add(place)).text;
                said.push((!text.is_null()).then(|| CStr::from_ptr(text).to_string_lossy().into_owned()));
                erase(text);
            }
            libc::free(answers.cast());
            Ok(said)
        }
    }

    #[test]
    fn every_question_gets_its_answer() {
        let mut heard = Vec::new();
        let mut talk = |line: Line| {
            heard.push(line.clone());
            match line {
                Line::Asks { is_secret: true, .. } => Some("รหัส 1".to_string()),
                Line::Asks { .. } => Some(String::new()),
                Line::Tells(_) | Line::Fails(_) => None,
            }
        };
        let said = asks(&[(4, "Hello"), (3, "No"), (ASKS_SECRET, "Password: "), (ASKS, "Code: ")], &mut talk).unwrap();
        assert_eq!(said, [None, None, Some("รหัส 1".into()), Some(String::new())]);
        let asked = |text: &str, is_secret| Line::Asks { text: text.into(), is_secret };
        let (told, failed) = (Line::Tells("Hello".into()), Line::Fails("No".into()));
        assert_eq!(heard, [told, failed, asked("Password: ", true), asked("Code: ", false)]);
    }

    #[test]
    fn fingers_count_where_the_login_takes_them() {
        let is = |service: &str| {
            names_fingers(
                service,
                &|name| {
                    let text = match name {
                        "debian" => "@include common-auth\n",
                        "common-auth" => "auth [success=2 default=ignore] pam_fprintd.so max-tries=1 # x\n",
                        "fedora" => "auth       substack     system-auth\n",
                        "system-auth" => "auth required pam_env.so\nauth sufficient pam_fprintd.so\n",
                        "without" => {
                            "# auth pam_fprintd.so\nauth required pam_unix.so\nsession optional pam_fprintd.so\n"
                        }
                        "round" => "auth include round\n",
                        _ => return None,
                    };
                    Some(text.to_string())
                },
                0,
            )
        };
        assert!(is("debian") && is("fedora"));
        assert!(!is("without") && !is("round") && !is("nothing"));
    }

    #[test]
    fn who_gives_up_gets_nothing() {
        let mut count = 0;
        let mut talk = |_: Line| {
            count += 1;
            (count == 1).then(|| "first".to_string())
        };
        assert_eq!(asks(&[(ASKS_SECRET, "One"), (ASKS_SECRET, "Two")], &mut talk), Err(NO_CONVERSATION));
        assert_eq!(asks(&[(ASKS_SECRET, "One")], &mut |_| Some("a\0b".into())), Err(NO_CONVERSATION));
    }
}
