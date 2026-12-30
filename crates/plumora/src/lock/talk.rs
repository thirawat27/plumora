//! The conversation with PAM, seen from the screen. It waits for nothing: what the other processes say is
//! heard when it comes, and what was typed is handed over when somebody asks for it.

use super::pam::{LONGEST, PATH, sign};
use super::secret::{MOST, Secret, wipe};
use crate::shell::media::clean;
use rustix::net::{AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, recv, send, socketpair};
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// So long a module may wait for something else, such as a finger, before what was typed goes to another
/// conversation.
const PATIENCE: Duration = Duration::from_millis(600);

/// What a module says in so short a time belongs together, such as why it refuses and for how long.
const BREATH: Duration = Duration::from_millis(100);

/// An empty password that was wrong is not sent again so soon: a cat on the Enter key would close the account.
const PAUSE: Duration = Duration::from_secs(30);

/// What waits so long for its turn, because a module hangs, is forgotten: the person may have gone.
const TURN: Duration = Duration::from_secs(30);

/// How a try has ended that did not open.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Wrong,
    Expired,
    /// Nothing can be checked at all.
    Broken,
}

/// What PAM asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    /// Without a text it is the usual one, for the password.
    pub text: Option<String>,
    /// Whether the answer can be seen while it is typed.
    pub is_open: bool,
}

/// One process that asks PAM.
pub struct Check {
    socket: OwnedFd,
    child: Option<Child>,
    question: Option<Question>,
    /// Whether it has an answer, and has said nothing since then.
    is_checking: bool,
    /// Whether it has ever got one.
    was_answered: bool,
    /// What it has said last, which is often why it ends.
    said: Option<String>,
    said_at: Option<Instant>,
}

impl Check {
    fn over(socket: OwnedFd, child: Option<Child>) -> Self {
        Self {
            socket,
            child,
            question: None,
            is_checking: false,
            was_answered: false,
            said: None,
            said_at: None,
        }
    }

    /// Starts one. It gets only what it needs of the environment: the modules are programs of others.
    fn start() -> io::Result<Self> {
        let (own, its) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None)?;
        let mut command = Command::new("/proc/self/exe");
        command.arg("lock-check").stdin(Stdio::from(its)).stdout(Stdio::null()).env_clear();
        let is_known = |name: &str| {
            name.starts_with("LC_")
                || name.starts_with("XDG_")
                || matches!(name, "LANG" | "LANGUAGE" | "HOME" | "USER" | "LOGNAME")
        };
        command.envs(std::env::vars_os().filter(|(name, _)| name.to_str().is_some_and(is_known)));
        command.env("PATH", PATH);
        let child = command.spawn()?;
        Ok(Self::over(own, Some(child)))
    }

    /// The next thing that it says. `None` is nothing now, and an end that says nothing is a "no".
    fn hear(&self) -> Option<(u8, String)> {
        let mut room = [0; LONGEST];
        loop {
            return match recv(&self.socket, &mut room, RecvFlags::DONTWAIT) {
                Ok((_, 0)) => Some((sign::NO, String::new())),
                Ok((_, length)) => {
                    let text = String::from_utf8_lossy(&room[1..length.min(LONGEST)]);
                    Some((room[0], clean(&text)))
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(rustix::io::Errno::AGAIN) => None,
                Err(_) => Some((sign::NO, String::new())),
            };
        }
    }

    fn answer(&mut self, secret: &mut Secret) {
        // The sign tells an empty answer from none.
        let mut message = [0; MOST + 1];
        let length = secret.bytes().len() + 1;
        message[0] = b'.';
        message[1..length].copy_from_slice(secret.bytes());
        // If it is gone, it is heard next.
        _ = send(&self.socket, &message[..length], SendFlags::NOSIGNAL | SendFlags::DONTWAIT);
        wipe(&mut message);
        secret.clear();
        self.question = None;
        (self.is_checking, self.was_answered) = (true, true);
    }
}

impl Drop for Check {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            _ = child.kill();
            // It is dead at once, unless a module waits for a broken device.
            std::thread::spawn(move || child.wait());
        }
    }
}

type Start = fn() -> io::Result<Check>;

pub struct Talk {
    start: Start,
    /// The first one, and another one for a password while that one waits for something else.
    checks: Vec<Check>,
    /// What was entered and nobody has taken yet, and since when.
    waiting: Secret,
    since: Option<Instant>,
    /// When an empty password was wrong.
    empty: Option<Instant>,
    is_empty_sent: bool,
    /// How many have ended without asking for what waits.
    refused: u32,
    /// What a module has said last, and whether that is bad news.
    pub note: Option<(String, bool)>,
    pub failure: Option<Failure>,
    /// PAM has said "yes".
    is_open: bool,
}

impl Talk {
    pub fn new() -> io::Result<Self> {
        Self::with(Check::start)
    }

    fn with(start: Start) -> io::Result<Self> {
        Ok(Self {
            start,
            checks: Vec::new(),
            waiting: Secret::new()?,
            since: None,
            empty: None,
            is_empty_sent: false,
            refused: 0,
            note: None,
            failure: None,
            is_open: false,
        })
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Whether something that was entered is being checked.
    pub fn is_busy(&self) -> bool {
        self.since.is_some() || self.checks.iter().any(|check| check.is_checking)
    }

    /// What is asked now. The question for a second thing goes before that for a password.
    pub fn question(&self) -> Option<&Question> {
        self.checks[self.asking()?].question.as_ref()
    }

    /// Whose question that is, and who gets the answer. Among those that only ask for the password it is the last one.
    fn asking(&self) -> Option<usize> {
        let question = |check: &Check, has_text: bool| {
            check.question.as_ref().is_some_and(|question| question.text.is_some() || !has_text)
        };
        let special = self.checks.iter().position(|check| question(check, true));
        special.or_else(|| self.checks.iter().rposition(|check| question(check, false)))
    }

    /// Somebody is there: a module can begin to wait for a finger.
    pub fn wake(&mut self) {
        if self.checks.is_empty() && !self.is_open {
            self.begin();
        }
    }

    fn begin(&mut self) {
        match (self.start)() {
            Ok(check) => self.checks.push(check),
            Err(error) => {
                eprintln!("nothing can be checked: {error}");
                self.failure = Some(Failure::Broken);
                self.waiting.clear();
                self.since = None;
            }
        }
    }

    /// Takes over what was typed, unless something else waits already.
    pub fn enter(&mut self, typed: &mut Secret, now: Instant) {
        let is_too_soon = || self.empty.is_some_and(|last| now.duration_since(last) < PAUSE);
        if self.since.is_some() || self.is_open || (typed.is_empty() && is_too_soon()) {
            return;
        }
        typed.move_to(&mut self.waiting);
        (self.since, self.failure, self.note, self.refused) = (Some(now), None, None, 0);
        self.step(now);
    }

    /// The person has gone, or has changed their mind. What is checked already goes on.
    pub fn forget(&mut self) {
        self.waiting.clear();
        self.since = None;
    }

    /// Ends all conversations, such as after the computer slept: a module can wait for a device that is no longer there.
    pub fn end(&mut self) {
        if !self.is_busy() {
            self.checks.clear();
            self.note = None;
        }
    }

    /// Hears what was said, and hands over what waits. Whether there was anything new.
    pub fn step(&mut self, now: Instant) -> bool {
        let mut is_new = false;
        let mut index = 0;
        while index < self.checks.len() && !self.is_open {
            let Some((what, text)) = self.checks[index].hear() else {
                index += 1;
                continue;
            };
            is_new = true;
            let check = &mut self.checks[index];
            let ask = |text: Option<String>, is_open| Some(Question { text, is_open });
            match what {
                sign::PASSWORD => check.question = ask(None, false),
                sign::SECRET => check.question = ask(Some(text), false),
                sign::OPEN => check.question = ask(Some(text), true),
                sign::INFO | sign::ERROR => {
                    if !text.is_empty() {
                        let is_same = check.said_at.is_some_and(|last| now.duration_since(last) < BREATH);
                        let text = match check.said.take().filter(|said| is_same && said.len() < LONGEST) {
                            Some(said) if said != text => format!("{said} {text}"),
                            _ => text,
                        };
                        (check.said, check.said_at) = (Some(text.clone()), Some(now));
                        self.note = Some((text, what == sign::ERROR));
                    }
                }
                sign::YES => {
                    self.is_open = true;
                    self.waiting.clear();
                    self.since = None;
                }
                // Also what nobody knows.
                _ => {
                    let check = self.checks.remove(index);
                    self.over(what, &check, now);
                    continue;
                }
            }
            self.checks[index].is_checking = false;
        }
        if self.since.is_some_and(|since| since + TURN <= now) {
            self.forget();
            is_new = true;
        }
        self.hand_over(now);
        is_new
    }

    fn over(&mut self, what: u8, check: &Check, now: Instant) {
        let was_answered = check.was_answered;
        if what == sign::EXPIRED {
            self.failure = Some(Failure::Expired);
        } else if was_answered {
            self.failure = Some(Failure::Wrong);
        }
        if std::mem::take(&mut self.is_empty_sent) && was_answered {
            self.empty = Some(now);
        }
        if was_answered || self.since.is_some() {
            self.note = check.said.clone().map(|text| (text, true));
        } else {
            // What it has waited for does not count any more. Bad news explain why.
            self.note.take_if(|(_, is_bad)| !*is_bad);
        }
        if !was_answered && self.since.is_some() {
            // An account that is locked for some minutes is refused before anybody asks for the password.
            self.refused += 1;
            if self.refused > 1 {
                self.forget();
                self.failure = self.failure.or(self.note.is_none().then_some(Failure::Broken));
            }
        }
    }

    fn hand_over(&mut self, now: Instant) {
        let Some(since) = self.since.filter(|_| !self.is_open) else { return };
        if let Some(asking) = self.asking() {
            self.is_empty_sent = self.waiting.is_empty();
            self.checks[asking].answer(&mut self.waiting);
            self.since = None;
            return;
        }
        let is_late = now.duration_since(since) >= PATIENCE;
        let is_checking = self.checks.iter().any(|check| check.is_checking);
        if self.checks.is_empty() || (self.checks.len() == 1 && is_late && !is_checking) {
            self.begin();
        }
    }

    /// When `step` has something to do although nobody has said anything.
    pub fn due(&self) -> Option<Instant> {
        let is_waiting = self.checks.len() == 1 && !self.checks[0].is_checking;
        self.since.map(|since| since + if is_waiting { PATIENCE } else { TURN })
    }

    pub fn files(&self) -> impl Iterator<Item = BorrowedFd<'_>> {
        self.checks.iter().map(|check| check.socket.as_fd())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        /// The other ends, in the order in which they were started.
        static OTHERS: RefCell<Vec<OwnedFd>> = const { RefCell::new(Vec::new()) };
    }

    fn start() -> io::Result<Check> {
        let (own, its) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, SocketFlags::CLOEXEC, None)?;
        OTHERS.with_borrow_mut(|others| others.push(its));
        Ok(Check::over(own, None))
    }

    /// The other end goes. Another test may start a program in this moment, which has a copy of it until it runs, so
    /// that to close it is not enough.
    fn end(index: usize) {
        let other = OTHERS.with_borrow_mut(|others| others.remove(index));
        rustix::net::shutdown(&other, rustix::net::Shutdown::Both).unwrap();
    }

    fn count() -> usize {
        OTHERS.with_borrow(Vec::len)
    }

    fn say(index: usize, message: &[u8]) {
        OTHERS.with_borrow(|others| send(&others[index], message, SendFlags::empty()).unwrap());
    }

    /// What was answered, if anything was.
    fn answered(index: usize) -> Option<Vec<u8>> {
        let mut room = [0; MOST + 1];
        OTHERS.with_borrow(|others| {
            let (_, length) = recv(&others[index], &mut room, RecvFlags::DONTWAIT).ok()?;
            Some(room[..length].to_vec())
        })
    }

    fn typed(text: &str) -> Secret {
        let mut secret = Secret::new().unwrap();
        secret.push(text.as_bytes());
        secret
    }

    #[test]
    fn only_yes_opens() {
        for last in [&b"N"[..], b"X", b"?", b"yes", b"EYou are in", b"IY", b"PY"] {
            let mut talk = Talk::with(start).unwrap();
            let now = Instant::now();
            let index = count();
            talk.enter(&mut typed("a"), now);
            say(index, b"P");
            talk.step(now);
            assert_eq!(answered(index), Some(b".a".to_vec()));
            say(index, last);
            talk.step(now);
            assert!(!talk.is_open(), "{last:?}");
        }
        // One that ends without a word.
        let mut talk = Talk::with(start).unwrap();
        let index = count();
        talk.enter(&mut typed("a"), Instant::now());
        say(index, b"P");
        talk.step(Instant::now());
        end(index);
        talk.step(Instant::now());
        assert!(!talk.is_open() && !talk.is_busy());
        assert_eq!(talk.failure, Some(Failure::Wrong));
        let index = count();
        talk.enter(&mut typed("b"), Instant::now());
        say(index, b"P");
        say(index, b"Y");
        talk.step(Instant::now());
        assert!(talk.is_open());
    }

    #[test]
    fn the_next_password_waits_until_the_last_one_was_checked() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.enter(&mut typed("wrong"), now);
        say(index, b"P");
        talk.step(now);
        assert_eq!(answered(index), Some(b".wrong".to_vec()));
        let mut second = typed("right");
        // PAM waits for seconds now, which is no reason for a second conversation.
        talk.enter(&mut second, now);
        talk.step(now + Duration::from_secs(3));
        assert!(second.is_empty() && talk.is_busy() && count() == index + 1);
        // A third one stays in the field.
        let mut third = typed("third");
        talk.enter(&mut third, now);
        assert_eq!(third.bytes(), b"third");
        say(index, b"N");
        talk.step(now);
        assert_eq!((talk.failure, count()), (Some(Failure::Wrong), index + 2));
        say(index + 1, b"P");
        talk.step(now);
        assert_eq!(answered(index + 1), Some(b".right".to_vec()));
    }

    #[test]
    fn a_password_can_be_typed_while_a_finger_is_waited_for() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.wake();
        talk.wake();
        say(index, b"IPlace your finger");
        talk.step(now);
        assert_eq!((count(), talk.note.clone()), (index + 1, Some(("Place your finger".to_string(), false))));
        talk.enter(&mut typed("a"), now);
        assert_eq!((count(), talk.due()), (index + 1, Some(now + PATIENCE)));
        talk.step(now + PATIENCE);
        assert_eq!((count(), talk.due()), (index + 2, Some(now + TURN)));
        say(index + 1, b"P");
        talk.step(now + PATIENCE);
        assert_eq!((answered(index), answered(index + 1)), (None, Some(b".a".to_vec())));
        // The password was wrong, and the finger still counts. There are never more than two.
        talk.enter(&mut typed("b"), now);
        talk.step(now + 9 * PATIENCE);
        assert_eq!(count(), index + 2);
        say(index + 1, b"N");
        say(index, b"Y");
        talk.step(now + 9 * PATIENCE);
        assert!(talk.is_open());
    }

    #[test]
    fn nothing_waits_for_ever_behind_a_module_that_hangs() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.enter(&mut typed("wrong"), now);
        say(index, b"P");
        talk.step(now);
        talk.enter(&mut typed("right"), now);
        assert_eq!(talk.due(), Some(now + TURN));
        talk.step(now + TURN);
        assert!(talk.waiting.is_empty() && talk.due().is_none());
        // Hours later nobody is there who has typed it.
        say(index, b"N");
        talk.step(now + 100 * TURN);
        assert_eq!((count(), talk.is_busy()), (index + 1, false));
    }

    #[test]
    fn a_second_question_is_asked() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.wake();
        say(index, b"P");
        talk.step(now);
        assert_eq!(talk.question(), Some(&Question { text: None, is_open: false }));
        talk.enter(&mut typed("a"), now);
        assert_eq!(talk.question(), None);
        say(index, b"VOne-time code: ");
        talk.step(now);
        assert_eq!(
            talk.question(),
            Some(&Question { text: Some("One-time code:".to_string()), is_open: true })
        );
        assert!(!talk.is_busy());
        talk.enter(&mut typed("123"), now);
        assert_eq!([answered(index), answered(index)], [Some(b".a".to_vec()), Some(b".123".to_vec())]);
    }

    #[test]
    fn an_empty_password_is_not_sent_again_and_again() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.enter(&mut typed(""), now);
        say(index, b"P");
        talk.step(now);
        assert_eq!(answered(index), Some(b".".to_vec()));
        say(index, b"N");
        talk.step(now);
        talk.enter(&mut typed(""), now + Duration::from_secs(5));
        assert!(!talk.is_busy());
        talk.enter(&mut typed("a"), now + Duration::from_secs(5));
        assert!(talk.is_busy());
        talk.forget();
        assert!(!talk.is_busy());
        talk.enter(&mut typed(""), now + PAUSE);
        assert!(talk.is_busy());
    }

    #[test]
    fn who_is_refused_without_a_question_hears_why() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.enter(&mut typed("a"), now);
        for turn in 0..2 {
            assert!(talk.is_busy());
            say(index + turn, b"IThe account is locked for 10 minutes");
            say(index + turn, b"N");
            talk.step(now);
        }
        assert_eq!((talk.is_busy(), count()), (false, index + 2));
        assert_eq!(talk.note, Some(("The account is locked for 10 minutes".to_string(), true)));
        // Two sentences of one breath stay together.
        talk.wake();
        say(index + 2, b"ILocked after 3 tries.");
        say(index + 2, b"I(8 minutes left)");
        talk.step(now);
        assert_eq!(talk.note, Some(("Locked after 3 tries. (8 minutes left)".to_string(), false)));
        say(index + 2, b"IPlace your finger");
        talk.step(now + BREATH);
        assert_eq!(talk.note, Some(("Place your finger".to_string(), false)));
        say(index + 2, b"N");
        talk.step(now + BREATH);
        // Without a reason it is at least said that nothing was checked.
        talk.enter(&mut typed("a"), now);
        for turn in 3..5 {
            say(index + turn, b"N");
            talk.step(now);
        }
        assert_eq!((talk.is_busy(), talk.failure), (false, Some(Failure::Broken)));
    }

    #[test]
    fn a_finger_that_nobody_gave_is_no_wrong_password() {
        let (mut talk, now, index) = (Talk::with(start).unwrap(), Instant::now(), count());
        talk.wake();
        say(index, b"IPlace your finger");
        say(index, b"N");
        talk.step(now);
        assert_eq!((talk.failure, talk.note.clone()), (None, None));
        // Why it was wrong stays there to read.
        talk.enter(&mut typed("a"), now);
        say(index + 1, b"P");
        talk.step(now);
        say(index + 1, b"EThe account is locked");
        say(index + 1, b"N");
        talk.step(now);
        assert_eq!(talk.failure, Some(Failure::Wrong));
        assert_eq!(talk.note, Some(("The account is locked".to_string(), true)));
    }

    #[test]
    fn the_question_that_is_shown_is_the_one_that_is_answered() {
        let mut talk = Talk::with(start).unwrap();
        let now = Instant::now();
        let first = count();
        talk.enter(&mut typed("a"), now);
        // The first one waits for a finger, so that another one asks for the password.
        let now = now + PATIENCE;
        talk.step(now);
        say(first + 1, b"P");
        talk.step(now);
        assert_eq!(answered(first + 1), Some(b".a".to_vec()));
        say(first, &[&[sign::SECRET], &b"Number of the card"[..]].concat());
        say(first + 1, &[&[sign::SECRET], &b"Code"[..]].concat());
        talk.step(now);
        assert_eq!(talk.question().unwrap().text.as_deref(), Some("Number of the card"));
        talk.enter(&mut typed("1"), now);
        assert_eq!((answered(first), answered(first + 1)), (Some(b".1".to_vec()), None));
    }
}
