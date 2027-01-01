//! Which notices there are, which of them are on the screen, and what their programs have to hear.

use std::time::{Duration, Instant};

use plumora_link::{Button, Notice, Sender, Weight};

use crate::read::{Came, Stays};
use crate::ways::{Way, Ways};

/// More are never on the screen together.
const SHOWN: usize = 3;
/// More do not wait for a place there, and none waits longer: it would be no news.
const WAITING: usize = 20;
const PATIENCE: Duration = Duration::from_secs(30);
/// More are not kept, and not more of one program.
const KEPT: usize = 100;
const KEPT_OF_ONE: usize = 30;
/// So many of the last ones keep the pixels that they brought along.
const WITH_PIXELS: usize = 16;
/// How long they still stay when the pointer has left them.
const REST: Duration = Duration::from_millis(2500);

/// Why one has gone, as programs count it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Time = 1,
    Person = 2,
    Program = 3,
    Other = 4,
}

/// What a program hears about the notice with this number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// With this its window may come to the front. It comes before the next one.
    Token(u32, String),
    Chosen(u32, String),
    Replied(u32, String),
    Closed(u32, Why),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Until there is a place on the screen. Since when.
    Waits(Instant),
    /// The turn in which it came there, and when it goes.
    Shown(u32, Option<Instant>),
    Kept,
}

#[derive(Clone, Debug)]
struct Entry {
    notice: Notice,
    /// Nothing if its program has gone.
    owner: Option<String>,
    stays: Stays,
    is_transient: bool,
    is_resident: bool,
    stage: Stage,
}

impl Entry {
    fn is_shown(&self) -> bool {
        matches!(self.stage, Stage::Shown(..))
    }

    /// Nobody is there any more who could do something.
    fn leave(&mut self) {
        self.owner = None;
        (self.notice.buttons, self.notice.opens, self.notice.reply) = (Vec::new(), false, None);
    }
}

#[derive(Default)]
pub struct Board {
    all: Vec<Entry>,
    ways: Ways,
    hour: u8,
    /// Others see the screen.
    is_shown: bool,
    /// Somebody looks at those on the screen, so none of them goes.
    is_held: bool,
    /// The number of the last one, and the last turn.
    last: u32,
    turn: u32,
    /// What somebody has closed last.
    closed: Vec<Entry>,
    senders: Vec<Sender>,
    /// For whom, and what.
    words: Vec<(String, Word)>,
    is_new: bool,
}

impl Board {
    /// The number of a new one, or of that whose place it takes.
    pub fn come(&mut self, came: Came, replaces: u32, now: Instant, time: i64) -> u32 {
        let Came { mut notice, owner, stays, is_transient, is_resident } = came;
        let is_known = |sender: &Sender| sender.program == notice.from.program;
        if !notice.from.program.is_empty() && !self.senders.iter().any(is_known) {
            self.senders.push(notice.from.clone());
            self.senders.drain(..self.senders.len().saturating_sub(KEPT));
        }
        let same = |entry: &Entry| {
            let known = &entry.notice;
            let is_same = (&known.from, &known.title, &known.text) == (&notice.from, &notice.title, &notice.text);
            // Nobody has to be told the same twice at the same time.
            if replaces == 0 { is_same && entry.stage != Stage::Kept } else { known.number == replaces }
        };
        let place = self.all.iter().position(same);
        let before = place.map(|place| self.all.remove(place));
        let number = if replaces == 0 { self.next() } else { replaces };
        (notice.number, notice.time) = (number, time);
        self.turn = self.turn.wrapping_add(1);
        notice.turn = self.turn;
        self.is_new = true;
        if let Some(before) = before.as_ref().filter(|before| before.notice.number != number) {
            self.tell_closed(before, Why::Other);
        }
        let (way, is_urgent) = (self.ways.of(&notice.from), notice.weight == Weight::Urgent);
        let is_loud = match way {
            Way::Usual => is_urgent || !self.is_quiet(),
            Way::Always => true,
            Way::List | Way::Nothing => false,
        };
        if way == Way::Nothing || is_transient && !is_loud {
            self.words.extend(owner.map(|owner| (owner, Word::Closed(number, Why::Other))));
            return number;
        }
        // How far something is changes all the time, and that is no news.
        let is_news = before.as_ref().is_none_or(|before| before.notice.text != notice.text || is_urgent);
        let stage = match before.as_ref().map(|before| before.stage) {
            _ if !is_loud => Stage::Kept,
            Some(Stage::Shown(turn, _)) => Stage::Shown(turn, self.end(stays, now)),
            Some(Stage::Waits(since)) => Stage::Waits(since),
            Some(Stage::Kept) if !is_news || notice.done.is_some() => Stage::Kept,
            Some(Stage::Kept) | None => Stage::Waits(now),
        };
        let entry = Entry { notice, owner, stays, is_transient, is_resident, stage };
        // One that somebody looks at stays where it is.
        let place = place.filter(|_| entry.is_shown()).unwrap_or(self.all.len());
        self.all.insert(place, entry);
        self.forget_old();
        number
    }

    fn next(&mut self) -> u32 {
        loop {
            self.last = self.last.wrapping_add(1);
            let is_free = self.all.iter().chain(&self.closed).all(|entry| entry.notice.number != self.last);
            if self.last != 0 && is_free {
                return self.last;
            }
        }
    }

    fn end(&self, stays: Stays, now: Instant) -> Option<Instant> {
        let usual = Duration::from_secs(self.ways.seconds.into());
        match stays {
            Stays::Usual => Some(now + usual),
            Stays::For(long) => Some(now + long.max(usual)),
            Stays::UntilClosed => None,
        }
    }

    fn forget_old(&mut self) {
        let newest = self.all.last().map(|entry| entry.notice.from.program.clone()).unwrap_or_default();
        let is_of = |entry: &&Entry| entry.notice.from.program == newest;
        let program = (self.all.iter().filter(is_of).count() > KEPT_OF_ONE).then_some(newest);
        if program.is_some() || self.all.len() > KEPT {
            let goes = |entry: &Entry| {
                !entry.is_shown() && program.as_ref().is_none_or(|program| entry.notice.from.program == *program)
            };
            if let Some(place) = self.all.iter().position(goes) {
                let gone = self.all.remove(place);
                self.tell_closed(&gone, Why::Other);
            }
        }
        let with = self.all.iter_mut().rev().filter(|entry| !entry.is_shown());
        for notice in with.skip(WITH_PIXELS).map(|entry| &mut entry.notice) {
            notice.picture = notice.picture.take().filter(|picture| picture.pixels.is_none());
        }
    }

    fn tell_closed(&mut self, entry: &Entry, why: Why) {
        if let Some(owner) = &entry.owner {
            self.words.push((owner.clone(), Word::Closed(entry.notice.number, why)));
        }
    }

    /// Ends those whose time is over, and shows the next ones.
    pub fn look(&mut self, now: Instant) {
        let ended = |entry: &Entry| matches!(entry.stage, Stage::Shown(_, Some(end)) if end <= now);
        while let Some(place) = self.all.iter().position(|entry| !self.is_held && ended(entry)) {
            self.put_away(place);
        }
        let waits = |entry: &Entry| matches!(entry.stage, Stage::Waits(_));
        let mut left = self.all.iter().filter(|entry| waits(entry)).count();
        while let Some(place) = self.all.iter().position(|entry| match entry.stage {
            Stage::Waits(since) => left > WAITING || now.duration_since(since) >= PATIENCE,
            _ => false,
        }) {
            left -= 1;
            self.put_away(place);
        }
        while self.all.iter().filter(|entry| entry.is_shown()).count() < SHOWN {
            let is_urgent = |entry: &Entry| entry.notice.weight == Weight::Urgent;
            let urgent = self.all.iter().position(|entry| waits(entry) && is_urgent(entry));
            let Some(place) = urgent.or_else(|| self.all.iter().position(waits)) else { break };
            self.turn = self.turn.wrapping_add(1);
            self.all[place].stage = Stage::Shown(self.turn, self.end(self.all[place].stays, now));
            self.is_new = true;
        }
    }

    /// From the screen into the list, unless it was only for the screen.
    fn put_away(&mut self, place: usize) {
        self.is_new = true;
        if self.all[place].is_transient {
            let gone = self.all.remove(place);
            return self.tell_closed(&gone, Why::Time);
        }
        self.all[place].stage = Stage::Kept;
        // Its program has said how long, and waits for the end.
        if matches!(self.all[place].stays, Stays::For(_)) {
            let entry = self.all[place].clone();
            self.tell_closed(&entry, Why::Time);
            self.all[place].leave();
        }
    }

    /// When `look` has something to do.
    pub fn due(&self) -> Option<Instant> {
        let due = |entry: &Entry| match entry.stage {
            Stage::Waits(since) => Some(since + PATIENCE),
            Stage::Shown(_, end) => end.filter(|_| !self.is_held),
            Stage::Kept => None,
        };
        self.all.iter().filter_map(due).min()
    }

    pub fn hold(&mut self, is: bool, now: Instant) {
        if std::mem::replace(&mut self.is_held, is) && !is {
            for entry in &mut self.all {
                if let Stage::Shown(_, Some(end)) = &mut entry.stage {
                    *end = (*end).max(now + REST);
                }
            }
        }
    }

    pub fn close(&mut self, number: u32, why: Why) {
        let Some(place) = self.all.iter().position(|entry| entry.notice.number == number) else { return };
        let gone = self.all.remove(place);
        self.tell_closed(&gone, why);
        self.is_new = true;
        if why == Why::Person {
            self.closed = vec![gone];
        }
    }

    pub fn close_all(&mut self) {
        let all = std::mem::take(&mut self.all);
        for entry in &all {
            self.tell_closed(entry, Why::Person);
        }
        if !all.is_empty() {
            (self.closed, self.is_new) = (all, true);
        }
    }

    /// Those that somebody has closed last come back into the list. Their programs know that they were closed, and so
    /// they have no buttons any more.
    pub fn bring_back(&mut self) {
        for mut entry in std::mem::take(&mut self.closed).into_iter().filter(|entry| !entry.is_transient) {
            entry.leave();
            entry.stage = Stage::Kept;
            self.all.push(entry);
            self.is_new = true;
        }
        self.all.sort_by_key(|entry| entry.notice.time);
    }

    /// The one with this number, and who hears what somebody does with it.
    fn owned(&self, number: u32) -> Result<(&Entry, String), String> {
        let entry = self.all.iter().find(|entry| entry.notice.number == number).ok_or("this notice has gone")?;
        Ok((entry, entry.owner.clone().ok_or("the program of this notice has gone")?))
    }

    pub fn choose(&mut self, number: u32, button: String, token: Option<String>) -> Result<(), String> {
        let (entry, owner) = self.owned(number)?;
        let Notice { buttons, opens, .. } = &entry.notice;
        if !(buttons.iter().any(|known| known.name == button) || *opens && button == Button::WHOLE) {
            return Err("this notice has no such button".into());
        }
        let token = token.map(|token| (owner.clone(), Word::Token(number, token)));
        self.words.extend(token);
        self.words.push((owner, Word::Chosen(number, button)));
        self.used(number);
        Ok(())
    }

    pub fn reply(&mut self, number: u32, text: String) -> Result<(), String> {
        let (entry, owner) = self.owned(number)?;
        if entry.notice.reply.is_none() || text.trim().is_empty() {
            return Err("there is nothing to answer".into());
        }
        self.words.push((owner, Word::Replied(number, text)));
        self.used(number);
        Ok(())
    }

    fn used(&mut self, number: u32) {
        let Some(place) = self.all.iter().position(|entry| entry.notice.number == number) else { return };
        self.is_new = true;
        if self.all[place].is_resident {
            self.all[place].stage = Stage::Kept;
        } else {
            let gone = self.all.remove(place);
            self.tell_closed(&gone, Why::Person);
        }
    }

    /// A program has left the bus, or all have.
    pub fn left(&mut self, owner: Option<&str>) {
        for entry in &mut self.all {
            if entry.owner.is_some() && owner.is_none_or(|owner| entry.owner.as_deref() == Some(owner)) {
                let had = &entry.notice;
                self.is_new |= had.opens || had.reply.is_some() || !had.buttons.is_empty();
                entry.leave();
            }
        }
    }

    pub fn set_ways(&mut self, ways: Ways) {
        self.ways = ways;
        self.fall_quiet();
    }

    pub fn set_hour(&mut self, hour: u8) {
        if std::mem::replace(&mut self.hour, hour) != hour {
            self.fall_quiet();
        }
    }

    /// Whether others see the screen, or a video of it is made.
    pub fn set_shown(&mut self, is_shown: bool) {
        if std::mem::replace(&mut self.is_shown, is_shown) != is_shown {
            self.fall_quiet();
        }
    }

    /// Whoever wants to be left alone does not have to wait until those on the screen have gone.
    fn fall_quiet(&mut self) {
        // Whether it is quiet is told, too.
        self.is_new = true;
        while self.is_quiet() {
            let is_loud = |entry: &Entry| {
                entry.notice.weight == Weight::Urgent || self.ways.of(&entry.notice.from) == Way::Always
            };
            let place = self.all.iter().position(|entry| entry.stage != Stage::Kept && !is_loud(entry));
            let Some(place) = place else { return };
            self.put_away(place);
        }
    }

    pub fn is_quiet(&self) -> bool {
        self.ways.is_quiet_at(self.hour) || self.ways.while_shown && self.is_shown
    }

    pub fn popups(&self) -> Vec<Notice> {
        let turn = |entry: &&Entry| if let Stage::Shown(turn, _) = entry.stage { turn } else { 0 };
        let mut shown: Vec<&Entry> = self.all.iter().filter(|entry| entry.is_shown()).collect();
        shown.sort_by_key(turn);
        shown.into_iter().map(|entry| entry.notice.clone()).collect()
    }

    pub fn list(&self) -> Vec<Notice> {
        self.all.iter().filter(|entry| !entry.is_transient).map(|entry| entry.notice.clone()).collect()
    }

    pub fn senders(&self) -> &[Sender] {
        &self.senders
    }

    pub fn take_words(&mut self) -> Vec<(String, Word)> {
        std::mem::take(&mut self.words)
    }

    /// Whether something has changed since the last time.
    pub fn take_new(&mut self) -> bool {
        std::mem::take(&mut self.is_new)
    }
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
