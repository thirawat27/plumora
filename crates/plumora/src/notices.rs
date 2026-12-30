//! The messages of programs. This desktop shows them itself, as the service `org.freedesktop.Notifications`:
//! `server` hears the programs, `dress` gives every message its picture, and the shell shows what is in the
//! `store`. With the setting `old-messages`, and while this desktop is not there, `mako` does it.

mod dress;
mod keep;
mod marks;
mod picture;
mod readers;
mod rules;
mod server;
mod signs;
mod store;
mod wire;

pub use keep::kept_quiet;
pub use marks::{Look, Marked};
pub use picture::Small;
pub use rules::{PARTS, Rest, Rule, Sender};
pub use signs::Sign;
pub use store::{DEFAULT, Message};

use crate::shell::Shell;
use crate::worker::Teller;
use rules::Rules;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender as Way, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use store::{Say, Store};

/// What the threads share.
#[derive(Default)]
struct State {
    store: Store,
    rules: Rules,
    signs: signs::Signs,
    rest: Rest,
    /// Whether a program fills the screen.
    is_full: bool,
    /// Whether others see the screen, or it is recorded.
    is_shared: bool,
    /// Whether something waits to be written down, and since when nothing was.
    is_changed: bool,
    has_new_rules: bool,
    kept: Option<Instant>,
}

struct Shared {
    state: Mutex<State>,
    /// Rings when there is something to dress or to keep.
    work: Condvar,
    /// Whether the shell has been told that there is something new, and has not looked yet.
    is_told: AtomicBool,
    teller: Teller,
    jobs: Way<Job>,
}

/// What the thread does that speaks on the bus.
enum Job {
    Say(Vec<Say>),
    /// The person has clicked: the program may take the keyboard with this.
    Token(u32, String),
    /// Whether this desktop shows the messages, or mako.
    Serve(bool),
    /// Whether programs may put signs beside their icons.
    Signs(bool),
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

/// Whether mako shows the messages, because the person wants that.
static IS_OLD: AtomicBool = AtomicBool::new(false);

/// The seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

impl Shared {
    fn open(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn say(&self, said: Vec<Say>) {
        if !said.is_empty() {
            _ = self.jobs.send(Job::Say(said));
        }
    }

    /// Tells the shell once, however much is new, until it has looked.
    fn ring(&self) {
        if !self.is_told.swap(true, Ordering::AcqRel) {
            self.teller.tell(Shell::hear_notices);
        }
    }

    /// Does something with the messages, and tells everybody who has to know.
    fn change(&self, change: impl FnOnce(&mut Store) -> Vec<Say>) {
        let said = self.alter(change);
        self.say(said);
    }

    /// The same for the thread that speaks on the bus: it says at once itself what the programs have to hear.
    fn alter(&self, change: impl FnOnce(&mut Store) -> Vec<Say>) -> Vec<Say> {
        let mut state = self.open();
        let before = state.store.turn;
        let said = change(&mut state.store);
        let is_new = state.store.turn != before;
        state.is_changed |= is_new;
        drop(state);
        if is_new {
            self.work.notify_one();
            self.ring();
        }
        said
    }
}

/// The messages as the shell sees them.
#[derive(Default)]
pub struct Notices {
    shared: Option<Arc<Shared>>,
    /// The newest last.
    pub list: Vec<Arc<Message>>,
    /// The programs that have sent something, the newest first, and what they may do.
    pub programs: Vec<(Sender, Rule)>,
    pub signs: Vec<(String, Sign)>,
    /// Buttons that were clicked, until the compositor lets their programs come to the front.
    pub wanted: Vec<(u32, String)>,
    settings: Option<(bool, bool, Rest)>,
    is_full: bool,
    is_shared: bool,
}

impl Notices {
    /// Begins to hear the programs, once in a session.
    pub fn start(&mut self, teller: Teller, is_old: bool) {
        IS_OLD.store(is_old, Ordering::Release);
        let (jobs, work) = channel();
        let mut state = State { rules: Rules::load(), ..Default::default() };
        let bus = keep::load(&mut state.store);
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            work: Condvar::new(),
            is_told: AtomicBool::new(false),
            teller,
            jobs,
        });
        if SHARED.set(shared.clone()).is_err() {
            return;
        }
        self.shared = Some(shared.clone());
        self.look();
        let own = shared.clone();
        std::thread::spawn(move || dress::run(&own));
        std::thread::spawn(move || server::run(&shared, &work, bus));
    }

    fn send(&self, job: Job) {
        if let Some(shared) = &self.shared {
            _ = shared.jobs.send(job);
        }
    }

    /// Takes over the settings, which can change at any time.
    pub fn follow(&mut self, is_old: bool, has_signs: bool, rest: Rest) {
        let before = self.settings.replace((is_old, has_signs, rest));
        if before == self.settings {
            return;
        }
        if before.is_none_or(|(before, ..)| before != is_old) {
            IS_OLD.store(is_old, Ordering::Release);
            self.send(Job::Serve(!is_old));
        }
        if before.is_none_or(|(_, before, _)| before != has_signs) {
            self.send(Job::Signs(has_signs));
        }
        if let Some(shared) = &self.shared {
            shared.open().rest = rest;
        }
    }

    /// Whether a program fills the screen now.
    pub fn set_full(&mut self, is_full: bool) {
        if self.is_full != is_full {
            self.is_full = is_full;
            if let Some(shared) = &self.shared {
                shared.open().is_full = is_full;
            }
        }
    }

    /// Whether others see the screen now.
    pub fn set_shared(&mut self, is_shared: bool) {
        if self.is_shared != is_shared {
            self.is_shared = is_shared;
            if let Some(shared) = &self.shared {
                shared.open().is_shared = is_shared;
            }
        }
    }

    /// Takes over what is new.
    pub fn look(&mut self) {
        let Some(shared) = &self.shared else { return };
        shared.is_told.store(false, Ordering::Release);
        let state = shared.open();
        self.list = state.store.all().iter().filter(|message| message.is_ready).cloned().collect();
        self.programs = state.rules.all().iter().rev().cloned().collect();
        self.signs = state.signs.all().to_vec();
    }

    fn change(&mut self, change: impl FnOnce(&mut Store) -> Vec<Say>) {
        if let Some(shared) = &self.shared {
            shared.change(change);
        }
        // Here it is so at once, and the shell need not be told what it did.
        self.look();
    }

    /// These were shown long enough.
    pub fn rest(&mut self, ids: &[u32]) {
        self.change(|store| ids.iter().flat_map(|id| store.rest(*id)).collect());
    }

    /// The person has closed these.
    pub fn dismiss(&mut self, ids: &[u32]) {
        self.change(|store| ids.iter().flat_map(|id| store.dismiss(*id)).collect());
    }

    /// A button was clicked, or the message itself. The token lets the program come to the front.
    pub fn act(&mut self, id: u32, key: &str, token: Option<String>) {
        if let Some(token) = token.filter(|token| !token.is_empty()) {
            self.send(Job::Token(id, token));
        }
        self.change(|store| store.act(id, key));
    }

    pub fn answer(&mut self, id: u32, text: &str) {
        self.change(|store| store.answer(id, text));
    }

    pub fn clear(&mut self, key: Option<&str>) {
        self.change(|store| store.clear(key));
    }

    /// The person has seen the messages of a program, or all.
    pub fn see(&mut self, key: Option<&str>) {
        let is_one =
            |message: &&Arc<Message>| message.is_new && key.is_none_or(|key| message.sender.key == key);
        if self.list.iter().any(|message| is_one(&message)) {
            self.change(|store| {
                store.see(key);
                Vec::new()
            });
        }
    }

    pub fn set_rule(&mut self, key: &str, part: usize, on: bool) {
        if let Some(shared) = &self.shared {
            let mut state = shared.open();
            state.rules.set(key, part, on);
            state.has_new_rules = true;
            drop(state);
            shared.work.notify_one();
        }
        self.look();
    }

    /// How many messages of a program nobody has seen.
    pub fn count_new(&self, key: &str) -> usize {
        self.list.iter().filter(|message| message.is_new && message.sender.key == key).count()
    }
}

/// Whether mako shows the messages of this desktop. Another process knows it from the settings.
pub fn is_old() -> bool {
    if SHARED.get().is_some() {
        IS_OLD.load(Ordering::Acquire)
    } else {
        crate::style::Style::read().old_messages
    }
}

/// Mako starts again with the look and the settings of now, if it is the one that shows the messages.
pub fn tell_mako() {
    if is_old() {
        crate::shell::run(&["plumora-notify"]);
    }
}

/// Whether messages wait in the list because the person has said so.
pub fn is_quiet() -> bool {
    SHARED.get().map_or_else(kept_quiet, |shared| shared.open().store.is_quiet)
}

pub fn set_quiet(on: bool) {
    if let Some(shared) = SHARED.get() {
        shared.open().store.is_quiet = on;
        keep::keep_quiet(on);
    }
}

/// A message for the lock screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Missed {
    pub id: u32,
    pub sender: Sender,
    /// What it says, if the person allows its program to show that to everybody.
    pub words: Option<(String, String)>,
}

/// The messages that came after a time, in seconds since 1970, the newest first: for a lock screen that gives
/// the time at which it began. In a process of its own it hears of them about a second later.
pub fn missed(since: u64) -> Vec<Missed> {
    let read = || {
        let (mut store, rules) = (Store::default(), Rules::load());
        keep::load(&mut store);
        missed_in(&store, &rules, since)
    };
    SHARED.get().map_or_else(read, |shared| {
        let state = shared.open();
        missed_in(&state.store, &state.rules, since)
    })
}

fn missed_in(store: &Store, rules: &Rules, since: u64) -> Vec<Missed> {
    let list = store.all().iter().rev();
    let list = list.filter(|message| message.is_ready && message.when >= since);
    list.map(|message| {
        let is_public = rules.of(&message.sender.key).is_public;
        let words = is_public.then(|| (message.title.clone(), message.text.text.clone()));
        Missed { id: message.id, sender: message.sender.clone(), words }
    })
    .collect()
}

/// A moment in which the threads look again whether there is something to do.
const PAUSE: Duration = Duration::from_secs(1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_screen_shows_only_what_it_may() {
        let sender = |key: &str| Sender { key: key.to_string(), ..Default::default() };
        let message = |id: u32, key: &str, when: u64| Message {
            id,
            when,
            sender: sender(key),
            title: "Hello".to_string(),
            is_new: true,
            is_ready: true,
            ..Default::default()
        };
        let mut store = Store::default();
        store.put_back(vec![message(1, "a", 5), message(2, "b", 9), message(3, "a", 1)], 3);
        let mut rules = Rules::default();
        rules.learn(&sender("a"));
        rules.set("a", 3, true);
        let words = Some(("Hello".to_string(), String::new()));
        let expected = [
            Missed { sender: sender("b"), words: None, id: 2 },
            Missed { sender: sender("a"), words, id: 1 },
        ];
        assert_eq!(missed_in(&store, &rules, 5), expected);
        assert!(missed_in(&store, &rules, 10).is_empty());
    }
}
