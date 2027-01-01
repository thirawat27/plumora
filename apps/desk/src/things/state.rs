//! The things that are there, and what somebody does with them.

use std::env::home_dir;
use std::os::fd::BorrowedFd;
use std::time::Duration;

use alovira::input::Key;
use alovira::{Corners, Cursor, Rect, Response, Sense, Ui, Vec2};
use jiff::civil::DateTime;
use plumora_look::link::{Happening, Music, State, Topic};
use plumora_look::settings::Thing;
use plumora_look::words::{Words, now, to_say};
use plumora_look::{Desktop, card as ground};

use super::beat::Beats;
use super::card::{CORNERS, Card};
use super::ledger::{Ledger, Mark};
use super::month::Month;
use super::notes::Notes;
use super::seats::{Seat, cell_at, mark_of, nearest, seats, size};
use super::{coming, computer, music, note};
use crate::icons::REACH;
use crate::icons::acts::{Does, Offer};
use crate::icons::grid::{Cell, Grid};

/// So long a card needs from the pointer to its place, in seconds.
const LANDS: f64 = 0.16;
/// At least so often somebody looks at the clock while there is a day on a card, in seconds.
const LOOK: i64 = 600;

/// A card that somebody pulls.
struct Pull {
    thing: Thing,
    /// From the pointer to the corner of the card.
    held: Vec2,
    place: Rect,
    /// Where it goes.
    goal: Option<Cell>,
    /// Somebody has changed their mind, and only has to let go.
    is_over: bool,
}

/// What was done, for the one who has the menus and the history.
#[derive(Default)]
pub struct Did {
    pub is_pressed: bool,
    /// The menu of this one is wanted.
    pub menu: Option<Thing>,
    pub moved: Option<(Thing, Option<Mark>)>,
}

pub struct Things {
    pub(super) notes: Notes,
    month: Month,
    /// Nothing before the service has said something.
    coming: Option<Vec<Happening>>,
    music: Option<Music>,
    beats: Option<Beats>,
    /// Without the places of the things.
    grid: Option<Grid>,
    is_mirrored: bool,
    pub(super) seats: Vec<Seat>,
    pull: Option<Pull>,
    /// The one that somebody has let go, from where, and when.
    lands: Option<(Thing, Vec2, f64)>,
    /// A new note, into which the next letter goes.
    begins: Option<Thing>,
    /// The desktop had the keys.
    had_keys: bool,
}

impl Default for Things {
    fn default() -> Self {
        Self::with(Notes::of_session())
    }
}

impl Things {
    pub(super) fn with(notes: Notes) -> Self {
        Self {
            notes,
            month: Month::default(),
            coming: None,
            music: None,
            beats: None,
            grid: None,
            is_mirrored: false,
            seats: Vec::new(),
            pull: None,
            lands: None,
            begins: None,
            had_keys: false,
        }
    }

    /// Finds the places for all of them. Says where no icon can stand.
    pub fn lay(&mut self, grid: Grid, ledger: &mut Ledger) -> Vec<Rect> {
        let things: Vec<_> = ledger.there().iter().map(|thing| (*thing, ledger.mark(*thing))).collect();
        self.seats = seats(&grid, &things);
        let mark = |seat: &Seat| (seat.thing, mark_of(&grid, seat.cell, size(seat.thing)));
        let new: Vec<_> = self.seats.iter().filter(|seat| ledger.mark(seat.thing).is_none()).map(mark).collect();
        ledger.found(&new);
        self.is_mirrored = grid.place((0, 0)).center().x > grid.place((grid.count().0 - 1, 0)).center().x;
        self.grid = Some(grid);
        if self.pull.as_ref().is_some_and(|pull| !self.has(pull.thing)) {
            self.pull = None;
        }
        self.seats.iter().map(|seat| seat.place).collect()
    }

    fn has(&self, thing: Thing) -> bool {
        self.seats.iter().any(|seat| seat.thing == thing)
    }

    fn others(&self, thing: Thing) -> Vec<Seat> {
        self.seats.iter().filter(|seat| seat.thing != thing).copied().collect()
    }

    pub fn is_pulled(&self) -> bool {
        self.pull.as_ref().is_some_and(|pull| !pull.is_over)
    }

    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Did {
        let (time, now) = (ui.ctx.time(), now().datetime());
        let mut did = Did::default();
        self.follow_beats();
        let has_keys = ui.ctx.input.focused;
        if std::mem::replace(&mut self.had_keys, has_keys) && !has_keys {
            // Somebody writes elsewhere now, and the line that blinks would draw everything again all the time.
            ui.ctx.set_focus(None);
        }
        if self.has(Thing::Calendar) || self.has(Thing::Coming) {
            ui.ctx.request_repaint_after(until_new_day(now));
        }
        if let Some(goal) = self.pull.as_ref().filter(|pull| !pull.is_over).and_then(|pull| {
            let grid = self.grid.as_ref()?;
            Some(super::seats::place(grid, pull.goal?, size(pull.thing)))
        }) {
            show_goal(ui, goal);
        }
        // The one that is pulled lies above the others.
        let mut order = self.seats.clone();
        let pulled = self.pull.as_ref().map(|pull| pull.thing).or(self.lands.map(|(thing, ..)| thing));
        order.sort_by_key(|seat| Some(seat.thing) == pulled);
        let mut has_keys = false;
        for seat in order {
            let place = self.place(ui, &seat, time);
            let id = ui.name(("thing", seat.thing));
            let response = ui.interact(id, place, Sense::Drag);
            let input = &ui.ctx.input;
            if input.pointer.is_some_and(|at| place.contains(at)) {
                did.is_pressed |= input.pressed;
                // Also on a button in it. Where somebody writes, a finger opens the menu of the text.
                let is_text = seat.thing.is_note() && !response.secondary_clicked && ui.ctx.has_finger();
                if input.secondary_clicked && !is_text {
                    did.menu = Some(seat.thing);
                }
            }
            did.moved = self.point(ui, &response, &seat, time).or(did.moved);
            has_keys |= ui.at(id, place, |ui| self.show(ui, seat.thing, desktop, now)).inner;
        }
        if let Some(next) = self.notes.keep(time, !(has_keys && ui.ctx.input.focused)) {
            ui.ctx.request_repaint_after(Duration::from_secs_f64(next.max(0.01)));
        }
        did
    }

    /// Where it is drawn now.
    fn place(&mut self, ui: &mut Ui, seat: &Seat, time: f64) -> Rect {
        if let Some(pull) = self.pull.as_ref().filter(|pull| pull.thing == seat.thing && !pull.is_over) {
            return pull.place;
        }
        let Some((_, from, began)) = self.lands.filter(|(thing, ..)| *thing == seat.thing) else { return seat.place };
        let rest = 1.0 - ((time - began) / LANDS).clamp(0.0, 1.0) as f32;
        if rest <= 0.0 || ui.ctx.theme.reduce_motion {
            self.lands = None;
            return seat.place;
        }
        ui.ctx.request_repaint();
        seat.place.translate((from - seat.place.min) * (rest * rest * rest))
    }

    /// Follows the button or the finger that is down on a card. Says where the card stands from now on.
    fn point(&mut self, ui: &mut Ui, response: &Response, seat: &Seat, time: f64) -> Option<(Thing, Option<Mark>)> {
        let input = &ui.ctx.input;
        let (from, now) = (input.press_origin, input.pointer.unwrap_or(input.press_origin));
        if self.pull.is_none() && response.held && now.distance(from) > REACH && ui.ctx.may_lift() {
            let held = seat.place.min - from;
            self.pull = Some(Pull { thing: seat.thing, held, place: seat.place, goal: None, is_over: false });
        }
        let others = self.others(seat.thing);
        let pull = self.pull.as_mut().filter(|pull| pull.thing == seat.thing)?;
        if !pull.is_over {
            ui.ctx.set_cursor(Cursor::Grab);
            pull.place = Rect::from_min_size(now + pull.held, seat.place.size());
            let grid = self.grid.as_ref()?;
            pull.goal = nearest(grid, cell_at(grid, pull.place, self.is_mirrored), size(seat.thing), &others);
            if ui.ctx.input.canceled || ui.ctx.input.take_key(Key::Escape) {
                pull.is_over = true;
                self.lands = Some((seat.thing, pull.place.min, time));
                ui.ctx.request_repaint();
            }
        }
        if ui.ctx.input.down && !response.released {
            return None;
        }
        let pull = self.pull.take().filter(|pull| !pull.is_over)?;
        ui.ctx.request_repaint();
        self.lands = Some((seat.thing, pull.place.min, time));
        let goal = pull.goal.filter(|goal| *goal != seat.cell)?;
        Some((seat.thing, Some(mark_of(self.grid.as_ref()?, goal, size(seat.thing)))))
    }

    /// What is on a card. Says whether the keys belong to it.
    fn show(&mut self, ui: &mut Ui, thing: Thing, desktop: &mut Desktop, now: DateTime) -> bool {
        let area = ui.area();
        let paper = thing.is_note().then(|| note::paper(ui.ctx.theme.dark));
        ground(ui, area, CORNERS, paper);
        let mut card = Card { desktop, area, is_mirrored: self.is_mirrored };
        match thing {
            Thing::Calendar => self.month.show(ui, &mut card, now.date()),
            Thing::Coming => coming::show(ui, &card, self.coming.as_deref().unwrap_or_default(), now.date()),
            Thing::Music => music::show(ui, &mut card, self.music.as_ref()),
            Thing::Computer => computer::show(ui, &card, self.beats.as_ref().and_then(|beats| beats.last.as_ref())),
            Thing::Note(number) => {
                let begins = self.begins.take_if(|new| *new == thing).is_some();
                let did = note::show(ui, &card, self.notes.note(number), begins);
                if did.changed {
                    self.notes.change(number, ui.ctx.time());
                }
                return did.has_keys;
            }
        }
        false
    }

    /// Somebody only looks at the computer while there is the card for it.
    fn follow_beats(&mut self) {
        if !self.has(Thing::Computer) {
            self.beats = None;
            return;
        }
        if self.beats.is_none() {
            self.beats = Beats::new(home_dir().unwrap_or_else(|| "/".into()));
        }
        if let Some(beats) = &mut self.beats {
            beats.go_on();
        }
    }

    pub fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.beats.as_ref().map(Beats::bell)
    }

    pub fn listen(&mut self) -> bool {
        self.beats.as_mut().is_some_and(Beats::listen)
    }

    /// Nobody asks the services for what is not shown.
    pub fn topics(&self) -> &'static [Topic] {
        match (self.has(Thing::Coming), self.has(Thing::Music)) {
            (true, true) => &[Topic::Shelf, Topic::Coming, Topic::Music],
            (true, false) => &[Topic::Shelf, Topic::Coming],
            (false, true) => &[Topic::Shelf, Topic::Music],
            (false, false) => &[Topic::Shelf],
        }
    }

    pub fn hear(&mut self, state: State) {
        match state {
            State::Coming(coming) => self.coming = Some(coming),
            State::Music(music) => self.music = music,
            _ => {}
        }
    }

    /// What was written is kept now, because nobody knows when something is drawn again.
    pub fn rest(&mut self) {
        self.notes.keep(0.0, true);
    }

    /// What can be there, and whether there is a number and room for one more note. `at` is where it would stand.
    pub fn offers(&mut self, words: &Words, there: &[Thing], at: Vec2) -> (Vec<Offer>, bool) {
        let names = [
            (Thing::Calendar, to_say("Calendar")),
            (Thing::Coming, to_say("Next events")),
            (Thing::Music, to_say("Music")),
            (Thing::Computer, to_say("This computer")),
        ];
        let notes = self.notes.listed(there).into_iter().map(|(number, line)| {
            let text = if line.is_empty() { words.say("Note").to_string() } else { line };
            (Thing::Note(number), text)
        });
        let all = names.into_iter().map(|(thing, name)| (thing, words.say(name).to_string())).chain(notes);
        let offer = |(thing, text)| {
            let is_there = there.contains(&thing);
            Offer { thing, text, is_there, is_off: !is_there && self.room_for(thing, at).is_none() }
        };
        let offers = all.collect::<Vec<_>>().into_iter().map(offer).collect();
        let one_more = self.notes.new_one(there).is_some_and(|new| self.room_for(Thing::Note(new), at).is_some());
        (offers, one_more)
    }

    fn room_for(&self, thing: Thing, at: Vec2) -> Option<Mark> {
        let grid = self.grid.as_ref()?;
        let cell = nearest(grid, grid.at(at), size(thing), &self.others(thing))?;
        Some(mark_of(grid, cell, size(thing)))
    }

    /// What becomes of a thing when somebody has chosen this in the menu that was opened at this place.
    pub fn does(&mut self, does: Does, at: Vec2, there: &[Thing]) -> Option<(Thing, Option<Mark>)> {
        let thing = match does {
            Does::Turn(thing) if there.contains(&thing) => return Some((thing, None)),
            Does::Turn(thing) => thing,
            Does::NewNote => Thing::Note(self.notes.new_one(there)?),
            _ => return None,
        };
        let mark = self.room_for(thing, at)?;
        self.begins = (does == Does::NewNote).then_some(thing);
        Some((thing, Some(mark)))
    }
}

/// Where a card goes that somebody pulls.
fn show_goal(ui: &mut Ui, place: Rect) {
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, Corners::Round(CORNERS), accent.fade(0.2));
    // White alone is not seen on a light wallpaper.
    ui.painter().stroke(place, Corners::Round(CORNERS), 1.5, accent.lerp(alovira::Color::WHITE, 0.25));
}

/// Until midnight, but not so long that a clock that was set would not be seen.
fn until_new_day(now: DateTime) -> Duration {
    let gone = i64::from(now.hour()) * 3600 + i64::from(now.minute()) * 60 + i64::from(now.second());
    Duration::from_secs((24 * 3600 - gone + 1).clamp(1, LOOK).unsigned_abs())
}
