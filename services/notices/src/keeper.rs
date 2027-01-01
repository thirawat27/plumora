//! Hears what programs send and what somebody does with it, and tells how it is.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use plumora_base::plain;
use plumora_bus::BUS;
use plumora_link::{Drawn, Notice, NoticeAct, NoticeStand, State, Weight};
use zbus::{Connection, Message};

use crate::board::{Board, Why};
use crate::bus::{self, NAME};
use crate::events::Event;
use crate::read::{Came, Stays};
use crate::ways::Ways;

/// At least between two times that all is told: programs often send several at once.
const TOGETHER: Duration = Duration::from_millis(30);
/// How often it looks at the clock while there are hours to look for. The computer may have slept.
const CLOCK: Duration = Duration::from_secs(60);
/// The name under which the desktop itself says something.
const OWN: &str = "plumora";
/// Longer answers are cut.
const LONGEST: usize = 4000;

/// The hour that it is now.
pub type Clock = Box<dyn Fn() -> u8 + Send>;

struct Keeper<'a> {
    connection: Connection,
    board: &'a mut Board,
    ways: &'a Mutex<Ways>,
    clock: &'a Clock,
    tell: &'a dyn Fn(State),
    /// Whether programs send them to us.
    is_ours: bool,
    has_hours: bool,
    /// When to tell how it is, and when that was done last.
    news: Option<Instant>,
    told: Instant,
}

pub fn run(
    address: Option<&str>,
    events: &Sender<Event>,
    heard: &Receiver<Event>,
    (ways, is_there): &(Arc<Mutex<Ways>>, Arc<AtomicBool>),
    (clock, tell): (&Clock, &dyn Fn(State)),
) {
    let mut board = Board::default();
    plumora_base::always("the bus of the session, for the notices", heard, || {
        let begun = bus::begin(address, events);
        let (is_ours, has_hours) = (begun.as_ref().is_ok_and(|(_, is_ours)| *is_ours), false);
        // Whoever starts later hears how it is, also without a bus.
        tell_all(&board, is_ours, tell);
        let (connection, _) = begun?;
        if !is_ours {
            plumora_base::complain!("plumora-daemon: another program shows the notices. When it ends, Plumora does");
        }
        let mut keeper = Keeper {
            connection,
            board: &mut board,
            ways,
            clock,
            tell,
            is_ours,
            has_hours,
            news: None,
            told: Instant::now(),
        };
        keeper.follow_ways();
        is_there.store(true, Ordering::Relaxed);
        keeper.follow(heard);
        is_there.store(false, Ordering::Relaxed);
        board.left(None);
        zbus::Result::Ok(())
    });
}

fn tell_all(board: &Board, is_ours: bool, tell: &dyn Fn(State)) {
    tell(State::Popups(board.popups()));
    tell(State::Notices(board.list()));
    tell(State::NoticeStand(NoticeStand { is_ours, is_quiet: board.is_quiet(), senders: board.senders().to_vec() }));
}

impl Keeper<'_> {
    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>) {
        loop {
            self.look(Instant::now());
            let clock = self.has_hours.then(|| Instant::now() + CLOCK);
            let due = self.board.due().into_iter().chain(self.news).chain(clock).min();
            let event = match due {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Came(came, replaces, number)) => number.give(self.come(*came, replaces)),
                Ok(Event::Back(number)) => self.board.close(number, Why::Program),
                Ok(Event::Heard(message)) => self.hear(&message),
                Ok(Event::Does(does)) => self.act(does),
                Ok(Event::Ways) => self.follow_ways(),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    fn come(&mut self, came: Came, replaces: u32) -> u32 {
        self.board.set_hour((self.clock)());
        let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        self.board.come(came, replaces, Instant::now(), time.as_secs().cast_signed())
    }

    fn follow_ways(&mut self) {
        let ways = self.ways.lock().unwrap_or_else(PoisonError::into_inner).clone();
        self.has_hours = ways.hours.is_some();
        self.board.set_ways(ways);
    }

    fn look(&mut self, now: Instant) {
        if self.has_hours {
            self.board.set_hour((self.clock)());
        }
        self.board.look(now);
        for (owner, word) in self.board.take_words() {
            if let Err(error) = bus::say(&self.connection, &owner, &word) {
                plumora_base::complain!(
                    "plumora-daemon: a program does not hear what was done with its notice: {error}"
                );
            }
        }
        if self.board.take_new() {
            // The first one at once: somebody may ask right after it.
            self.news.get_or_insert(now.max(self.told + TOGETHER));
        }
        if self.news.is_some_and(|news| news <= now) {
            (self.news, self.told) = (None, now);
            tell_all(self.board, self.is_ours, self.tell);
        }
    }

    fn hear(&mut self, message: &Message) {
        let header = message.header();
        if header.sender().is_none_or(|sender| sender.as_str() != BUS) {
            return;
        }
        let first = || message.body().deserialize::<(String,)>().is_ok_and(|(name,)| name == NAME);
        match header.member().map(|member| member.as_str()) {
            Some("NameOwnerChanged") => {
                let Ok((name, ..)) = message.body().deserialize::<(String, String, String)>() else { return };
                self.board.left(Some(&name));
            }
            Some(what @ ("NameAcquired" | "NameLost")) if first() => {
                let is_ours = what == "NameAcquired";
                if std::mem::replace(&mut self.is_ours, is_ours) != is_ours {
                    let who = if is_ours { "Plumora shows" } else { "another program shows" };
                    plumora_base::complain!("plumora-daemon: from now on {who} the notices");
                    self.news.get_or_insert_with(Instant::now);
                }
            }
            _ => {}
        }
    }

    fn act(&mut self, does: NoticeAct) {
        let done = match does {
            NoticeAct::Show { title, text, is_urgent, icon, file } => {
                self.come(own((&title, &text), is_urgent, icon, file), 0);
                Ok(())
            }
            NoticeAct::Close(number) => {
                self.board.close(number, Why::Person);
                Ok(())
            }
            NoticeAct::CloseAll => {
                self.board.close_all();
                Ok(())
            }
            NoticeAct::Back => {
                self.board.bring_back();
                Ok(())
            }
            NoticeAct::Hold(is) => {
                self.board.hold(is, Instant::now());
                Ok(())
            }
            NoticeAct::Choose { number, button, token } => self.board.choose(number, button, token),
            NoticeAct::Reply { number, text } => self.board.reply(number, text.chars().take(LONGEST).collect()),
        };
        if let Err(why) = done {
            plumora_base::complain!("plumora-daemon: {why}");
        }
    }
}

/// One of the desktop itself. No program waits for what becomes of it.
fn own((title, text): (&str, &str), is_urgent: bool, icon: String, file: Option<PathBuf>) -> Came {
    let from = plumora_link::Sender { program: OWN.into(), name: "Plumora".into() };
    let weight = if is_urgent { Weight::Urgent } else { Weight::default() };
    let (title, text) = (plain(title, 1, 200), plain(text, 12, 600));
    let file = file.filter(|file| file.is_absolute());
    let drawn = |name: String| Drawn { name, ..Drawn::default() };
    let picture = file.as_ref().and_then(|file| file.to_str()).map(|file| drawn(file.into()));
    let notice = Notice { from, title, text, weight, icon: drawn(icon), picture, file, ..Notice::default() };
    Came { notice, owner: None, stays: Stays::Usual, is_transient: false, is_resident: false }
}
