//! Who logs in, with which desktop, and what becomes of it.

use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::path::PathBuf;

use alovira::Ui;
use plumora_base::inputs::{INPUTS, is_tablet};
use plumora_base::{Bell, Heard, clean, prefix};
use plumora_look::programs::{Session, sessions};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::words::Language;
use plumora_look::{Backdrop, Desktop, DoorKeys, Program};

use crate::asked::{Asked, Next, Stand, Why};
use crate::kept::{self, Kept};
use crate::people::people;
use crate::power::{self, Way};
use crate::shown::{Does, Shown, Who};
use crate::talk::{Talk, Word};
use crate::view;

/// The desktop for whoever has not chosen one yet.
const OURS: &str = "plumora";

pub enum Event {
    /// About the try with this number.
    Says(u32, Word),
    /// What the computer can do.
    Ways(Vec<Way>),
    NotLeft(Way),
    /// Another screen shows the same.
    Changed,
}

pub struct Greeter {
    shown: Shown,
    talk: Talk,
    bell: Bell<Event>,
    heard: Heard<Event>,
    /// Of the last try. An older one may still hear something.
    number: u32,
    place: Option<PathBuf>,
    kept: Kept,
    backdrops: HashMap<ScreenId, Backdrop>,
    has_begun: bool,
    keys: DoorKeys,
    /// Nobody else says so here.
    is_tablet: bool,
}

/// Where the desktops lie: where everybody looks, where this program itself was put, and the usual places.
fn data() -> Vec<PathBuf> {
    let named = std::env::var_os("XDG_DATA_DIRS").unwrap_or_default();
    let usual = [prefix().join("share"), "/usr/local/share".into(), "/usr/share".into()];
    let mut all: Vec<PathBuf> = Vec::new();
    for folder in std::env::split_paths(&named).chain(usual) {
        if folder.is_absolute() && !all.contains(&folder) {
            all.push(folder);
        }
    }
    all
}

impl Greeter {
    pub fn new(bell: Bell<Event>, heard: Heard<Event>) -> Self {
        let says = bell.clone();
        let socket = std::env::var_os("GREETD_SOCK").map(PathBuf::from);
        let talk = Talk::begin(socket, move |number, word| {
            says.send(Event::Says(number, word));
        });
        let place = kept::place();
        let kept = Kept::read(place.as_deref());
        let people = people();
        let last = people.iter().position(|person| person.login == kept.person);
        let who = if people.is_empty() || last.is_none() && !kept.person.is_empty() {
            // Whoever was here last is known to the network alone.
            Who::Other(kept.person.clone())
        } else {
            Who::Person(last.unwrap_or(0))
        };
        let languages = Language::of_session().names();
        let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
        let shown = Shown {
            people,
            who: who.clone(),
            first: last.unwrap_or(0),
            sessions: sessions(&data(), &languages),
            session: 0,
            ways: Vec::new(),
            asked: Asked::default(),
            sees: false,
            not_left: None,
            menu: None,
            turn: 0,
        };
        let backdrops = HashMap::new();
        let is_tablet = std::fs::read_to_string(INPUTS).is_ok_and(|devices| is_tablet(&devices));
        let mut greeter = Self {
            shown,
            talk,
            bell,
            heard,
            number: 0,
            place,
            kept,
            backdrops,
            has_begun: false,
            keys: DoorKeys::default(),
            is_tablet,
        };
        greeter.look_for_ways();
        greeter.choose(who);
        greeter
    }

    /// Whether the desktop comes when this program has gone.
    pub fn has_begun(&self) -> bool {
        self.has_begun
    }

    fn look_for_ways(&self) {
        let bell = self.bell.clone();
        power::look(move |ways| {
            bell.send(Event::Ways(ways));
        });
    }

    /// For PAM.
    fn login(&self) -> &str {
        match &self.shown.who {
            Who::Person(number) => self.shown.people.get(*number).map_or("", |person| &person.login),
            Who::Other(name) => name,
        }
    }

    fn choose(&mut self, who: Who) {
        let shown = &mut self.shown;
        (shown.who, shown.sees, shown.not_left, shown.turn) = (who, false, None, shown.turn + 1);
        shown.asked.anew();
        if self.login().is_empty() {
            self.shown.asked.ask_login();
            self.number += 1;
            // PAM may still ask for whoever was here before.
            self.talk.cancel(self.number);
            return;
        }
        let find = |id: &str| self.shown.sessions.iter().position(|session| session.id == id);
        let last = self.kept.session(self.login()).and_then(find);
        self.shown.session = last.or_else(|| find(OURS)).unwrap_or(0);
        self.begin();
    }

    /// PAM is asked at once, so that a finger is enough.
    fn begin(&mut self) {
        self.number += 1;
        self.shown.asked.begin();
        self.talk.create(self.number, self.login().to_string());
    }

    /// Somebody has typed all of it.
    fn answer(&mut self) {
        let asked = &mut self.shown.asked;
        if asked.is_busy() {
            return;
        }
        if asked.asks_login() {
            let name = clean(&asked.typed);
            let known = self.shown.people.iter().position(|person| person.login == name);
            if !name.is_empty() {
                self.choose(known.map_or(Who::Other(name), Who::Person));
            }
            return;
        }
        if asked.stand == Stand::Open {
            return self.start();
        }
        let is_refused = matches!(asked.stand, Stand::Refused(_));
        if asked.is_secret() && asked.typed.is_empty() {
            // Whoever only wakes the screen with Enter has said nothing wrong.
            if is_refused {
                asked.stand = Stand::Checks;
                self.begin();
            }
            return;
        }
        if !asked.is_begun {
            self.begin();
        }
        let asked = &mut self.shown.asked;
        if asked.question.is_some() {
            self.send();
        } else {
            (asked.stand, asked.is_given) = (Stand::Checks, true);
        }
    }

    fn send(&mut self) {
        self.shown.sees = false;
        let typed = self.shown.asked.take();
        self.talk.answer(self.number, Some(typed));
    }

    /// It was the right person.
    fn start(&mut self) {
        let Some(session) = self.shown.sessions.get(self.shown.session) else {
            self.shown.asked.refuse(Why::NoSession);
            self.talk.cancel(self.number + 1);
            return;
        };
        self.shown.asked.stand = Stand::Begins;
        self.talk.start(self.number, command(session), surroundings(session));
    }

    fn hear(&mut self, word: Word, desktop: &mut Desktop) {
        match self.shown.asked.hear(word) {
            Next::Nothing => {}
            Next::Answer => self.send(),
            Next::GoOn => self.talk.answer(self.number, None),
            Next::Again => self.begin(),
            Next::Begin => self.start(),
            Next::Leave => {
                let (login, session) = (self.login().to_string(), self.shown.sessions.get(self.shown.session));
                let session = session.map(|session| session.id.clone()).unwrap_or_default();
                self.kept.keep(self.place.as_deref(), &login, &session);
                self.has_begun = true;
                desktop.unlock();
            }
        }
    }

    fn follow(&mut self, does: Does) {
        match does {
            Does::Answer => self.answer(),
            Does::Person(number) => self.choose(Who::Person(number)),
            Does::Other => self.choose(Who::Other(String::new())),
            Does::Session(number) => self.shown.session = number,
            Does::Way(way) => {
                let bell = self.bell.clone();
                self.shown.not_left = None;
                power::go(way, move || {
                    bell.send(Event::NotLeft(way));
                });
            }
            Does::Changes if self.shown.asked.stand == Stand::Wrong => self.shown.asked.stand = Stand::Asks,
            Does::Changes => {}
        }
    }
}

/// greetd gives the words to a shell in one line, so what means something there is quoted.
fn command(session: &Session) -> Vec<String> {
    let is_plain = |sign: char| sign.is_ascii_alphanumeric() || "-_./=:,+@%".contains(sign);
    let word = |word: &String| {
        if !word.is_empty() && word.chars().all(is_plain) {
            word.clone()
        } else {
            format!("'{}'", word.replace('\'', "'\\''"))
        }
    };
    session.words.iter().map(word).collect()
}

/// By these the desktop, logind and the programs know what has begun.
fn surroundings(session: &Session) -> Vec<String> {
    let desktops = if session.desktops.is_empty() { session.id.clone() } else { session.desktops.join(":") };
    [
        ("XDG_SESSION_TYPE", "wayland"),
        ("XDG_CURRENT_DESKTOP", &desktops),
        ("XDG_SESSION_DESKTOP", &session.id),
        ("DESKTOP_SESSION", &session.id),
    ]
    .map(|(name, value)| format!("{name}={value}"))
    .to_vec()
}

impl Program for Greeter {
    /// The window manager shows nothing but this then, and gives the keys to nobody else.
    fn locks(&self) -> bool {
        true
    }

    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let layer = |screen| Layer {
            name: "plumora-greeter",
            screen,
            depth: Depth::Lock,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: Keys::Always,
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.heard.file())
    }

    fn listen(&mut self, desktop: &mut Desktop) -> bool {
        let events = self.heard.take();
        let is_new = !events.is_empty();
        for event in events {
            match event {
                Event::Says(number, word) if number == self.number => self.hear(word, desktop),
                Event::Says(..) | Event::Changed => {}
                Event::Ways(ways) => self.shown.ways = ways,
                Event::NotLeft(way) => {
                    self.shown.not_left = Some(way);
                    self.look_for_ways();
                }
            }
        }
        is_new
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let is_there = |id: &ScreenId| desktop.screens.iter().any(|screen| screen.id == *id);
        self.backdrops.retain(|id, _| is_there(id));
        self.shown.menu.take_if(|(id, _)| !is_there(id));
        self.backdrops.entry(layer.screen).or_insert_with(Backdrop::soft).show(ui, &desktop.settings);
        desktop.is_tablet = self.is_tablet;
        if let Some(does) = view::show(ui, desktop, layer, &mut self.keys, &mut self.shown) {
            self.follow(does);
            ui.ctx.request_repaint();
            if desktop.screens.len() > 1 {
                self.bell.send(Event::Changed);
            }
        }
        Look::default()
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::programs::Session;

    use super::{command, surroundings};

    #[test]
    fn a_desktop_begins_with_its_own_words_and_names() {
        let words = ["env", "A=b", "a b", "it's", "$HOME", ""].map(String::from).to_vec();
        let mut session = Session { id: "sway".into(), name: "Sway".into(), words, desktops: Vec::new() };
        assert_eq!(command(&session), ["env", "A=b", "'a b'", r"'it'\''s'", "'$HOME'", "''"]);
        assert!(surroundings(&session).contains(&"XDG_CURRENT_DESKTOP=sway".to_string()));
        session.desktops = vec!["sway".into(), "wlroots".into()];
        assert_eq!(
            surroundings(&session),
            [
                "XDG_SESSION_TYPE=wayland",
                "XDG_CURRENT_DESKTOP=sway:wlroots",
                "XDG_SESSION_DESKTOP=sway",
                "DESKTOP_SESSION=sway"
            ]
        );
    }
}
