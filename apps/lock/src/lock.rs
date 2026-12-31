//! Whether somebody has shown who they are. The screens are only unlocked when PAM has said so, or in the first moments
//! after nobody was there, if somebody has chosen that.

use std::collections::HashMap;
use std::io::Write;
use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use alovira::Ui;
use plumora_base::{Bell, Heard, User, complain};
use plumora_look::link::{Notice, State, Topic};
use plumora_look::settings::{LOCK_GRACE, LOCK_NOTICES};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::words::now;
use plumora_look::{Backdrop, Desktop, Program};

use crate::asked::{Asked, Next, Stand};
use crate::checker::{Checker, Word};
use crate::hint;
use crate::view::{self, Around, Does};

pub enum Event {
    /// Of the checker with this number.
    Says(u32, Word),
    /// Another screen shows the same.
    Typed,
}

pub struct Lock {
    pub user: User,
    is_away: bool,
    bell: Bell<Event>,
    heard: Heard<Event>,
    asked: Asked,
    checker: Option<Checker>,
    /// Of the last checker. An older one may still say something.
    number: u32,
    since: Instant,
    is_locked: bool,
    /// Since when, in seconds since 1970.
    from: i64,
    around: Around,
    notices: Vec<Notice>,
    backdrops: HashMap<ScreenId, Backdrop>,
}

impl Lock {
    pub fn new(user: User, is_away: bool, bell: Bell<Event>, heard: Heard<Event>) -> Self {
        Self {
            user,
            is_away,
            bell,
            heard,
            asked: Asked::default(),
            checker: None,
            number: 0,
            since: Instant::now(),
            is_locked: false,
            from: now().timestamp().as_second(),
            around: Around::default(),
            notices: Vec::new(),
            backdrops: HashMap::new(),
        }
    }

    fn begin(&mut self) {
        self.asked.begin();
        self.number += 1;
        let (number, bell) = (self.number, self.bell.clone());
        let checker = Checker::begin(move |word| {
            bell.send(Event::Says(number, word));
        });
        self.checker = checker.map_err(|error| self.asked.stand = Stand::Broken(error.to_string())).ok();
    }

    /// Somebody has typed all of it.
    fn answer(&mut self, desktop: &mut Desktop) {
        if self.asked.stand == Stand::Open {
            return self.unlock(desktop);
        }
        let is_secret = self.asked.prompt.as_ref().is_none_or(|prompt| prompt.is_secret);
        // Who only wakes the screen with Enter has said nothing wrong.
        if self.asked.is_checked() || is_secret && self.asked.typed.is_empty() {
            return;
        }
        if self.checker.is_none() {
            self.begin();
        }
        if matches!(self.asked.stand, Stand::Broken(_)) && self.checker.is_none() {
            return;
        }
        self.asked.stand = Stand::Checks;
        if self.asked.prompt.is_some() {
            self.send();
        } else {
            self.asked.is_given = true;
        }
    }

    fn send(&mut self) {
        if let Some(checker) = &mut self.checker {
            checker.answer(std::mem::take(&mut self.asked.typed));
        }
    }

    fn unlock(&mut self, desktop: &mut Desktop) {
        self.checker = None;
        hint::say(false);
        desktop.unlock();
    }

    /// Whether whoever is there now was just gone, and needs no password.
    fn is_in_time(&self, desktop: &Desktop) -> bool {
        let grace = Duration::from_secs(desktop.settings.get(&LOCK_GRACE).max(0).unsigned_abs());
        self.is_away && self.is_locked && self.since.elapsed() < grace
    }
}

impl Program for Lock {
    fn locks(&self) -> bool {
        true
    }

    fn locked(&mut self) {
        (self.since, self.is_locked) = (Instant::now(), true);
        // The session waits for this word before the computer sleeps.
        if let Err(error) = writeln!(std::io::stdout(), "locked") {
            complain!("plumora-lock: nobody hears that the screens are locked: {error}");
        }
        drop(hint::tell(true));
        self.begin();
    }

    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let layer = |screen| Layer {
            name: "plumora-lock",
            screen,
            depth: Depth::Lock,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: Keys::Always,
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Notices, Topic::Power]
    }

    fn hear(&mut self, state: State, _: &mut Desktop) {
        match state {
            State::Notices(notices) => self.notices = notices,
            State::Power(power) => self.around.battery = power.battery,
            _ => {}
        }
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.heard.file())
    }

    fn listen(&mut self, desktop: &mut Desktop) -> bool {
        let events = self.heard.take();
        let is_new = !events.is_empty();
        for event in events {
            let Event::Says(number, word) = event else { continue };
            if number != self.number {
                continue;
            }
            let is_last = matches!(word, Word::Is(_) | Word::Broken(_));
            let next = self.asked.hear(word);
            if is_last {
                self.checker = None;
            }
            match next {
                Next::Nothing => {}
                Next::Answer => self.send(),
                Next::Again => self.begin(),
                Next::Unlock => self.unlock(desktop),
            }
        }
        is_new
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.backdrops.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.backdrops.entry(layer.screen).or_insert_with(Backdrop::soft).show(ui, &desktop.settings);
        let how = desktop.settings.get(&LOCK_NOTICES);
        self.around.news = view::news(&self.notices, self.from, how, &desktop.words);
        let is_in_time = self.is_in_time(desktop);
        let before = self.asked.typed.len();
        let does = view::show(ui, desktop, &self.user, &self.around, &mut self.asked);
        if before != self.asked.typed.len() {
            if self.asked.stand == Stand::Wrong {
                self.asked.stand = Stand::Asks;
            }
            if desktop.screens.len() > 1 {
                self.bell.send(Event::Typed);
            }
        }
        match does {
            Some(_) if is_in_time => self.unlock(desktop),
            Some(Does::Answer) => self.answer(desktop),
            Some(Does::Something) if self.asked.stand == Stand::Open => self.unlock(desktop),
            Some(Does::Something) | None => {}
        }
        Look::default()
    }
}
