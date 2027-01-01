//! Whether somebody has shown who they are. The screens are only unlocked when PAM has said so, or in the first moments
//! after nobody was there, if somebody has chosen that.

use std::collections::HashMap;
use std::io::Write;
use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use alovira::{Color, Ui};
use plumora_base::{Bell, Heard, User, complain};
use plumora_look::door::dim;
use plumora_look::link::{Act, Notice, Ringing, State, Topic, Weight};
use plumora_look::settings::{LOCK_GRACE, LOCK_NOTICES, LockNotices};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::words::now;
use plumora_look::{Backdrop, Desktop, DoorKeys, Program};

use crate::alarm;
use crate::asked::{Asked, Next, Stand};
use crate::checker::{Checker, Way, Word};
use crate::finger::{self, Finger};
use crate::hint;
use crate::key::{self, Key};
use crate::pam::takes_fingers;
use crate::view::{self, Around, Does};

/// So long the password waits for the reader.
const LATE: Duration = Duration::from_secs(2);

pub enum Event {
    /// Of the checker with this number.
    Says(u32, Word),
    /// Of the checker that waits for a finger.
    Finger(Word),
    /// Of the checker that waits for a security key.
    Key(Word),
    /// A security key was plugged in, or has gone.
    Plugged(bool),
    /// It is time to ask the key again.
    AskKey,
    /// It is time to look for a reader again.
    Look,
    /// The reader had time enough to come first.
    Late,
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
    finger: Finger,
    key: Key,
    /// Of the last checker. An older one may still say something.
    number: u32,
    since: Instant,
    is_locked: bool,
    /// Since when, in seconds since 1970.
    from: i64,
    around: Around,
    notices: Vec<Notice>,
    ringing: Vec<Ringing>,
    backdrops: HashMap<ScreenId, Backdrop>,
    keys: DoorKeys,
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
            finger: Finger::default(),
            key: Key::default(),
            number: 0,
            since: Instant::now(),
            is_locked: false,
            from: now().timestamp().as_second(),
            around: Around::default(),
            notices: Vec::new(),
            ringing: Vec::new(),
            backdrops: HashMap::new(),
            keys: DoorKeys::default(),
        }
    }

    fn begin(&mut self) {
        self.asked.begin();
        self.number += 1;
        let (number, bell) = (self.number, self.bell.clone());
        let checker = Checker::begin(Way::Usual, move |word| {
            bell.send(Event::Says(number, word));
        });
        self.checker = checker.map_err(|error| self.asked.stand = Stand::Broken(error.to_string())).ok();
    }

    /// For the password that is to be typed, if nobody has done it.
    fn begin_first(&mut self) {
        if self.number == 0 {
            self.begin();
        }
    }

    fn look_for_finger(&mut self) {
        let bell = self.bell.clone();
        self.finger.begin(move |word| {
            bell.send(Event::Finger(word));
        });
    }

    fn later(&self, time: Duration, event: Event) {
        let bell = self.bell.clone();
        std::thread::spawn(move || {
            std::thread::sleep(time);
            bell.send(event);
        });
    }

    fn hear_finger(&mut self, word: Word, desktop: &mut Desktop) {
        let next = self.finger.hear(word);
        self.asked.finger = self.finger.stand;
        // The reader is taken now, so that the other one does not wait for it, too.
        self.begin_first();
        match next {
            finger::Next::Nothing => {}
            finger::Next::Again(time) => self.later(time, Event::Look),
            finger::Next::Unlock => self.unlock(desktop),
        }
    }

    /// How the process that waits for a key tells it here.
    fn of_key(&self) -> impl Fn(Word) + Send + 'static {
        let bell = self.bell.clone();
        move |word| {
            bell.send(Event::Key(word));
        }
    }

    fn hear_key(&mut self, word: Word, desktop: &mut Desktop) {
        match self.key.hear(word) {
            key::Next::Nothing => {}
            key::Next::Again(time) => self.later(time, Event::AskKey),
            key::Next::Unlock => self.unlock(desktop),
        }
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
        (self.finger, self.key) = (Finger::default(), Key::default());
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
        let bell = self.bell.clone();
        key::watch(move |is_there| {
            bell.send(Event::Plugged(is_there));
        });
        if takes_fingers() {
            self.look_for_finger();
            self.later(LATE, Event::Late);
        } else {
            self.begin();
        }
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
        &[Topic::Notices, Topic::Power, Topic::Ringing]
    }

    fn hear(&mut self, state: State, _: &mut Desktop) {
        match state {
            // An alarm that rings stands above the clock, and nobody has to read it twice.
            State::Notices(mut notices) => {
                let rings = |it: &Notice| it.weight == Weight::Urgent && it.icon.name == "alarm";
                notices.retain(|notice| !(rings(notice) && notice.from.program == "plumora"));
                self.notices = notices;
            }
            State::Ringing(ringing) => self.ringing = ringing,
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
            let (number, word) = match event {
                Event::Says(number, word) => (number, word),
                Event::Finger(word) => {
                    self.hear_finger(word, desktop);
                    continue;
                }
                Event::Key(word) => {
                    self.hear_key(word, desktop);
                    continue;
                }
                Event::Plugged(is_there) => {
                    self.key.plugged(is_there, self.of_key());
                    continue;
                }
                Event::AskKey => {
                    self.key.begin(self.of_key());
                    continue;
                }
                Event::Look => {
                    self.look_for_finger();
                    continue;
                }
                Event::Late => {
                    self.begin_first();
                    continue;
                }
                Event::Typed => continue,
            };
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
        self.asked.has_key = self.key.waits;
        is_new
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.backdrops.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.backdrops.entry(layer.screen).or_insert_with(Backdrop::soft).show(ui, &desktop.settings);
        let how = desktop.settings.get(&LOCK_NOTICES);
        self.around.news = view::news(&self.notices, self.from, how, &desktop.words);
        let ringing = self.ringing.first().filter(|_| how != LockNotices::Nothing);
        self.around.alarm = ringing.map(|ringing| alarm::title(desktop, ringing, how));
        let is_in_time = self.is_in_time(desktop);
        let before = self.asked.typed.len();
        dim(ui);
        let room = self.keys.show(ui, layer.screen, desktop);
        if !self.keys.is_open(layer.screen) {
            let place = view::keys_place(ui.area(), desktop.words.is_from_right());
            self.keys.button(ui, place, Color::WHITE, layer.screen, desktop);
        }
        let does = view::show(ui, desktop, room, &self.user, &self.around, &mut self.asked);
        if before != self.asked.typed.len() {
            if self.asked.stand == Stand::Wrong {
                self.asked.stand = Stand::Asks;
            }
            if desktop.screens.len() > 1 {
                self.bell.send(Event::Typed);
            }
        }
        match does {
            Some(Does::Alarm(does)) => {
                desktop.act(Act::Alarm(does));
            }
            Some(_) if is_in_time => self.unlock(desktop),
            Some(Does::Answer) => self.answer(desktop),
            Some(Does::Something) if self.asked.stand == Stand::Open => self.unlock(desktop),
            Some(Does::Something) | None => {}
        }
        Look::default()
    }
}
