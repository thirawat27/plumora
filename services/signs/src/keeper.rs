//! Keeps what the programs show, and asks them again when they say that something has changed.

use std::collections::HashMap;
use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use plumora_link::{Line, Sign, SignAct, SignMenu, State};
use zbus::message::Flags;
use zbus::{Connection, Message, Variant};

use crate::badges::{self, Badges};
use crate::bus::{self, Listed};
use crate::calls::{self, BUS, Silence};
use crate::events::Event;
use crate::menu;
use crate::sign::{self, NAMES, Place, Told};

/// More signs than these are not shown, and not more of one program.
const MOST: usize = 64;
const MOST_OF_ONE: usize = 16;
/// Programs often tell several changes at once.
const SOON: Duration = Duration::from_millis(20);
/// Between two questions about the same sign, and when it changes all the time.
const REST: Duration = Duration::from_millis(200);
const LONG_REST: Duration = Duration::from_secs(1);
const OFTEN: u32 = 20;
/// Between two times that all is told.
const TOGETHER: Duration = Duration::from_millis(50);
/// A program that has never answered may be busy with its start.
const TRIES: u32 = 5;
/// How long until the bus is looked for again.
const AGAIN: Duration = Duration::from_secs(2);
const LONG_AGAIN: Duration = Duration::from_secs(60);

struct Item {
    number: u32,
    place: Place,
    /// Under which the program can be found, too.
    name: Option<String>,
    told: Option<Told>,
    is_asked: bool,
    /// Something has changed since the question.
    is_old: bool,
    /// When to ask, and when that was done last.
    next: Option<Instant>,
    last: Option<Instant>,
    /// How often it has changed without a longer rest.
    changes: u32,
    /// How often it has not answered.
    tries: u32,
}

struct Open {
    sign: u32,
    turn: u32,
    place: menu::Place,
    is_asked: bool,
    /// What to ask after the answer: again, and whether it is for a line that opens.
    next: Option<Option<i32>>,
}

struct Keeper<'a> {
    connection: Connection,
    events: &'a Sender<Event>,
    tell: &'a dyn Fn(State),
    listed: &'a Listed,
    items: Vec<Item>,
    badges: Badges,
    open: Option<Open>,
    /// Of the last sign and of the last menu.
    last: (u32, u32),
    /// When to tell how the signs and the numbers are.
    news: Option<Instant>,
}

pub fn run(address: Option<&str>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    let (listed, mut last, mut pause) = (Listed::default(), (0, 0), AGAIN);
    let mut before = String::new();
    loop {
        // Whoever starts later hears that there is nothing.
        tell(State::Signs(Vec::new()));
        tell(State::SignMenu(None));
        tell(State::Badges(Vec::new()));
        let why = match bus::begin(address, events, &listed) {
            Ok(connection) => {
                let (items, badges) = (Vec::new(), Badges::default());
                let mut keeper =
                    Keeper { connection, events, tell, listed: &listed, items, badges, open: None, last, news: None };
                keeper.look_around();
                keeper.follow(heard);
                (last, pause) = (keeper.last, AGAIN);
                listed.lock().unwrap_or_else(PoisonError::into_inner).clear();
                "it has ended".to_string()
            }
            Err(error) => error.to_string(),
        };
        if why != before {
            eprintln!("plumora-daemon: the bus of the session: {why}");
            before = why;
        }
        let until = Instant::now() + pause;
        pause = (pause * 2).min(LONG_AGAIN);
        // What comes meanwhile is for nobody.
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            if matches!(heard.recv_timeout(left), Err(RecvTimeoutError::Disconnected)) {
                return;
            }
        }
    }
}

impl Keeper<'_> {
    /// Finds the signs of programs that were there before.
    fn look_around(&mut self) {
        let names = bus::ask(&self.connection, "ListNames", &());
        let names = names.and_then(|answer| answer.body().deserialize::<Vec<String>>()).unwrap_or_default();
        let is_sign = |name: &&String| NAMES.iter().any(|start| name.starts_with(&format!("{start}-")));
        for name in names.iter().filter(is_sign) {
            self.take_in(name, "");
        }
    }

    /// Until the bus ends.
    fn follow(&mut self, heard: &Receiver<Event>) {
        loop {
            let due = self.items.iter().filter_map(|item| item.next).chain(self.news).min();
            let event = match due {
                Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match event {
                Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Event::Came(text, sender)) => self.take_in(&text, &sender),
                Ok(Event::Heard(message)) => self.hear(&message),
                Ok(Event::Read(place, answer)) => self.read(&place, *answer),
                Ok(Event::Menu(turn, lines)) => self.show_menu(turn, lines),
                Ok(Event::Does(number, does)) => self.act(number, does),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.look_at_time(Instant::now());
        }
    }

    fn take_in(&mut self, text: &str, sender: &str) {
        let Some(mut place) = Place::read(text, sender) else { return };
        let mut name = None;
        if !place.owner.starts_with(':') {
            let owner = bus::ask(&self.connection, "GetNameOwner", &(&place.owner,));
            let Ok(owner) = owner.and_then(|answer| answer.body().deserialize::<String>()) else { return };
            name = Some(std::mem::replace(&mut place.owner, owner));
        }
        if let Some(known) = self.items.iter_mut().find(|item| item.place == place) {
            known.name = known.name.take().or(name);
            return ask_again(known);
        }
        let of_one = self.items.iter().filter(|item| item.place.owner == place.owner).count();
        if self.items.len() >= MOST || of_one >= MOST_OF_ONE {
            return;
        }
        self.last.0 += 1;
        let mut item = Item {
            number: self.last.0,
            place,
            name,
            told: None,
            is_asked: false,
            is_old: false,
            next: None,
            last: None,
            changes: 0,
            tries: 0,
        };
        ask_again(&mut item);
        bus::say(&self.connection, "StatusNotifierItemRegistered", Some(&said(&item)));
        self.items.push(item);
        self.list();
    }

    fn remove(&mut self, is_gone: impl Fn(&Item) -> bool) {
        let gone: Vec<Item> = self.items.extract_if(.., |item| is_gone(item)).collect();
        for item in &gone {
            bus::say(&self.connection, "StatusNotifierItemUnregistered", Some(&said(item)));
            if self.open.as_ref().is_some_and(|open| open.sign == item.number) {
                self.close();
            }
        }
        if !gone.is_empty() {
            self.list();
            self.tell_soon();
        }
    }

    fn list(&self) {
        *self.listed.lock().unwrap_or_else(PoisonError::into_inner) = self.items.iter().map(said).collect();
    }

    fn hear(&mut self, message: &Message) {
        let header = message.header();
        let (Some(sender), Some(path), Some(interface), Some(member)) =
            (header.sender(), header.path(), header.interface(), header.member())
        else {
            return;
        };
        let (sender, path, member) = (sender.as_str(), path.as_str(), member.as_str());
        match interface.as_str() {
            BUS if sender == BUS && member == "NameOwnerChanged" => {
                let Ok((name, ..)) = message.body().deserialize::<(String, String, String)>() else { return };
                self.badges.left(&name);
                self.tell_soon();
                self.remove(|item| item.place.owner == name || item.name.as_ref() == Some(&name));
            }
            badges::NAME => {
                let body = message.body();
                if let Ok((program, values)) = body.deserialize::<(String, HashMap<String, Variant<'_>>)>() {
                    self.badges.take(&program, &values, sender);
                    self.tell_soon();
                }
            }
            menu::NAME => {
                let is_open = |open: &Open| open.place.owner == sender && open.place.path == path;
                if self.open.as_ref().is_some_and(is_open) && member != "ItemActivationRequested" {
                    self.ask_menu(None);
                }
            }
            // Everything that a sign says there is about it.
            _ => {
                let is_it = |item: &&mut Item| item.place.owner == sender && item.place.path == path;
                if let Some(item) = self.items.iter_mut().find(is_it) {
                    ask_again(item);
                }
            }
        }
    }

    fn look_at_time(&mut self, now: Instant) {
        for item in self.items.iter_mut().filter(|item| item.next.is_some_and(|next| next <= now)) {
            let is_often = item.last.is_some_and(|last| now - last < 3 * LONG_REST);
            item.changes = if is_often { item.changes + 1 } else { 0 };
            (item.next, item.last, item.is_asked, item.is_old) = (None, Some(now), true, false);
            let (place, connection, events) = (item.place.clone(), self.connection.clone(), self.events.clone());
            thread::spawn(move || {
                let answer = zbus::block_on(sign::ask(&connection, &place));
                let _ = events.send(Event::Read(place, Box::new(answer)));
            });
        }
        if self.news.is_some_and(|news| news <= now) {
            self.news = None;
            let seen = |item: &Item| {
                let told = item.told.as_ref().filter(|told| !told.is_passive)?;
                Some(Sign { number: item.number, ..told.sign.clone() })
            };
            (self.tell)(State::Signs(self.items.iter().filter_map(seen).collect()));
            (self.tell)(State::Badges(self.badges.all()));
        }
    }

    fn tell_soon(&mut self) {
        self.news.get_or_insert_with(|| Instant::now() + TOGETHER);
    }

    fn read(&mut self, place: &Place, answer: Result<Told, Silence>) {
        if answer == Err(Silence::Gone) {
            return self.remove(|item| item.place == *place);
        }
        let Some(item) = self.items.iter_mut().find(|item| item.place == *place) else { return };
        item.is_asked = false;
        match answer {
            Ok(told) => {
                item.tries = 0;
                let is_new = item.told.as_ref() != Some(&told);
                item.told = Some(told);
                if item.is_old {
                    ask_again(item);
                }
                if is_new {
                    self.tell_soon();
                }
            }
            Err(_) => {
                item.tries += 1;
                if item.is_old || item.told.is_none() && item.tries < TRIES {
                    item.next = Some(Instant::now() + LONG_REST);
                }
            }
        }
    }

    fn act(&mut self, number: u32, does: SignAct) {
        let Some(item) = self.items.iter().find(|item| item.number == number) else { return };
        let (place, Some(told)) = (item.place.clone(), &item.told) else { return };
        let is_open = self.open.as_ref().is_some_and(|open| open.sign == number);
        match does {
            SignAct::Use if !told.is_menu => self.call(number, place, told.interface, "Activate", true),
            SignAct::Use | SignAct::Menu => match told.menu.clone() {
                Some(path) => {
                    // Of another sign.
                    self.send_event(0, "closed");
                    self.last.1 += 1;
                    let place = menu::Place { owner: place.owner, path };
                    self.open = Some(Open { sign: number, turn: self.last.1, place, is_asked: false, next: None });
                    self.send_event(0, "opened");
                    self.ask_menu(Some(0));
                }
                None => self.call(number, place, told.interface, "ContextMenu", false),
            },
            SignAct::Open(line) if is_open => {
                self.send_event(line, "opened");
                self.ask_menu(Some(line));
            }
            SignAct::Choose(line) if is_open => {
                self.send_event(line, "clicked");
                self.close();
            }
            SignAct::Leave if is_open => self.close(),
            SignAct::Open(_) | SignAct::Choose(_) | SignAct::Leave => {}
            SignAct::Scroll(up, across) => {
                let sign = if place.counts_down() { -1 } else { 1 };
                for (far, way) in [(up, "vertical"), (across, "horizontal")] {
                    if far != 0 {
                        self.send(scroll(&place, told.interface, far.saturating_mul(sign), way));
                    }
                }
            }
        }
    }

    /// A program can take its time, so nobody waits for it here. One that does not know what a click is shows its menu.
    fn call(&self, number: u32, place: Place, interface: &'static str, what: &'static str, has_other: bool) {
        let (connection, events) = (self.connection.clone(), self.events.clone());
        thread::spawn(move || {
            let (owner, nowhere) = (Some(place.owner.as_str()), (0_i32, 0_i32));
            let call = connection.call_method(owner, place.path.as_str(), Some(interface), what, &nowhere);
            if has_other && zbus::block_on(call).is_err_and(|error| calls::is_refused(&error)) {
                let _ = events.send(Event::Does(number, SignAct::Menu));
            }
        });
    }

    /// Asks for the lines of the open menu, now or after the answer that is still to come.
    fn ask_menu(&mut self, opens: Option<i32>) {
        let Some(open) = &mut self.open else { return };
        if open.is_asked {
            open.next = Some(opens.or(open.next.flatten()));
            return;
        }
        (open.is_asked, open.next) = (true, None);
        let (turn, place) = (open.turn, open.place.clone());
        let (connection, events) = (self.connection.clone(), self.events.clone());
        thread::spawn(move || {
            let lines = zbus::block_on(menu::ask(&connection, &place, opens));
            let _ = events.send(Event::Menu(turn, lines));
        });
    }

    fn show_menu(&mut self, turn: u32, lines: Option<Vec<Line>>) {
        let Some(open) = self.open.as_mut().filter(|open| open.turn == turn) else { return };
        open.is_asked = false;
        // Some have none at first, and say so when they have made it.
        if let Some(lines) = lines.filter(|lines| !lines.is_empty()) {
            (self.tell)(State::SignMenu(Some(SignMenu { sign: open.sign, turn, lines })));
        }
        if let Some(next) = self.open.as_mut().and_then(|open| open.next.take()) {
            self.ask_menu(next);
        }
    }

    fn close(&mut self) {
        self.send_event(0, "closed");
        self.open = None;
        (self.tell)(State::SignMenu(None));
    }

    fn send_event(&self, line: i32, what: &str) {
        if let Some(open) = &self.open {
            self.send(menu::event(&open.place, line, what));
        }
    }

    /// Nobody answers to it.
    fn send(&self, message: zbus::Result<Message>) {
        let sent = message.and_then(|message| zbus::block_on(self.connection.send(&message)));
        if let Err(error) = sent {
            eprintln!("plumora-daemon: a program does not hear what was done with its icon: {error}");
        }
    }
}

/// Asks soon, but not all the time.
fn ask_again(item: &mut Item) {
    if item.is_asked {
        item.is_old = true;
        return;
    }
    let now = Instant::now();
    let rest = if item.changes > OFTEN { LONG_REST } else { REST };
    let earliest = item.last.map_or(now, |last| last + rest);
    item.next.get_or_insert(earliest.max(now + SOON));
}

/// How others name a sign.
fn said(item: &Item) -> String {
    format!("{}{}", item.name.as_ref().unwrap_or(&item.place.owner), item.place.path)
}

fn scroll(place: &Place, interface: &str, far: i32, way: &str) -> zbus::Result<Message> {
    Message::method_call(place.path.as_str(), "Scroll")
        .destination(place.owner.as_str())
        .interface(interface)
        .with_flags(Flags::NO_REPLY_EXPECTED)
        .build(&(far, way))
}
