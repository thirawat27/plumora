//! Plays somebody who puts cards on the desktop and pulls them, without a screen.

use std::fs;

use alovira::context::Viewport;
use alovira::input::{Event, Key};
use alovira::text::TextEngine;
use alovira::{Context, Rect, Ui, Vec2, vec2};
use plumora_look::Desktop;
use plumora_look::link::{Music, State, Topic};
use plumora_look::settings::Thing;

use super::ledger::{Ledger, Mark};
use super::notes::Notes;
use super::state::{Did, Things};
use crate::icons::acts::Does;
use crate::icons::grid::Grid;
use crate::testing::Disk;

const AREA: Rect = Rect { min: Vec2 { x: 0.0, y: 0.0 }, max: Vec2 { x: 1366.0, y: 720.0 } };
const CLOCK: Rect = Rect { min: Vec2 { x: 1100.0, y: 10.0 }, max: Vec2 { x: 1340.0, y: 120.0 } };

struct Stage {
    things: Things,
    ledger: Ledger,
    ctx: Context,
    desktop: Desktop,
    disk: Disk,
    time: f64,
    is_from_right: bool,
}

impl Stage {
    fn new(name: &str, there: &[Thing]) -> Self {
        let disk = Disk::new(name);
        let mut ledger = Ledger::default();
        ledger.follow(there.to_vec());
        let mut stage = Self {
            things: Things::with(Notes::from(Some(disk.0.clone()))),
            ledger,
            ctx: Context::new(TextEngine::new()),
            desktop: Desktop::new(&[]),
            disk,
            time: 0.0,
            is_from_right: false,
        };
        stage.hear([]);
        stage
    }

    /// Each in a picture of its own. Says what was done in all of them, and does it.
    fn hear(&mut self, events: impl IntoIterator<Item = Event>) -> Did {
        let mut all = Did::default();
        for event in events.into_iter().map(Some).chain([None]) {
            self.time += 0.02;
            let grid = Grid::new(AREA, vec![CLOCK], self.is_from_right);
            self.things.lay(grid, &mut self.ledger);
            let mut did = Did::default();
            self.ctx.run(Viewport::new(AREA.size(), 1.0), self.time, event, |ctx| {
                Ui::root(ctx, |ui| did = self.things.draw(ui, &mut self.desktop));
            });
            all.is_pressed |= did.is_pressed;
            all.menu = did.menu.or(all.menu);
            if let Some(moved) = did.moved {
                self.ledger.set(&[moved]);
                all.moved = Some(moved);
            }
        }
        all
    }

    fn place(&self, thing: Thing) -> Rect {
        self.things.seats.iter().find(|seat| seat.thing == thing).unwrap().place
    }

    /// At its upper edge, where no button is.
    fn grip(&self, thing: Thing) -> Vec2 {
        let place = self.place(thing);
        vec2(place.center().x, place.min.y + 6.0)
    }

    fn pull(&mut self, from: Vec2, to: Vec2) -> Did {
        self.time += 1.0;
        let middle = from + (to - from) * 0.5;
        self.hear([
            Event::PointerMoved(from),
            Event::PointerDown,
            Event::PointerMoved(middle),
            Event::PointerMoved(to),
            Event::PointerUp,
        ])
    }

    fn click(&mut self, at: Vec2) -> Did {
        self.time += 1.0;
        self.hear([Event::PointerMoved(at), Event::PointerDown, Event::PointerUp])
    }

    fn check(&self) {
        for (at, seat) in self.things.seats.iter().enumerate() {
            assert!(AREA.contains(seat.place.min) && AREA.contains(seat.place.max), "{seat:?}");
            for other in self.things.seats[at + 1..].iter().map(|other| other.place).chain([CLOCK]) {
                let both = seat.place.intersect(other);
                assert!(both.width() <= 0.0 || both.height() <= 0.0, "{seat:?} over {other:?}");
            }
        }
    }
}

const ALL: [Thing; 5] = [Thing::Calendar, Thing::Coming, Thing::Music, Thing::Computer, Thing::Note(1)];

#[test]
fn a_card_is_pulled_to_another_place() {
    let mut stage = Stage::new("pull", &ALL);
    stage.check();
    let (from, before) = (stage.grip(Thing::Music), stage.place(Thing::Music));
    let did = stage.pull(from, from + vec2(-700.0, 30.0));
    assert!(did.is_pressed && did.moved.is_some_and(|(thing, mark)| thing == Thing::Music && mark.is_some()));
    let after = stage.place(Thing::Music);
    assert!(after.min.x < before.min.x - 500.0, "{before:?} {after:?}");
    stage.check();
    // Over another one it goes beside that.
    let goal = stage.place(Thing::Calendar).center();
    stage.pull(stage.grip(Thing::Music), goal);
    stage.check();
    // Out of the screen it stays in it.
    stage.pull(stage.grip(Thing::Calendar), vec2(1360.0, 719.0));
    stage.check();
}

#[test]
fn it_goes_back_with_escape_and_after_a_short_way() {
    let mut stage = Stage::new("escape", &[Thing::Calendar]);
    let (from, before) = (stage.grip(Thing::Calendar), stage.place(Thing::Calendar));
    let far = vec2(200.0, 400.0);
    let did = stage.hear([
        Event::PointerMoved(from),
        Event::PointerDown,
        Event::PointerMoved(far),
        Event::Key(Key::Escape),
        Event::PointerMoved(far + vec2(50.0, 0.0)),
        Event::PointerUp,
    ]);
    assert!(did.moved.is_none() && !stage.things.is_pulled());
    assert!(stage.pull(from, from + vec2(4.0, 0.0)).moved.is_none());
    assert!(stage.pull(from, from + vec2(20.0, 10.0)).moved.is_none());
    assert_eq!(stage.place(Thing::Calendar), before);
}

#[test]
fn it_is_the_same_from_right_to_left() {
    let mut stage = Stage::new("right", &[Thing::Calendar]);
    stage.is_from_right = true;
    stage.hear([]);
    let from = stage.grip(Thing::Calendar);
    stage.pull(from, from + vec2(600.0, 110.0));
    let after = stage.place(Thing::Calendar);
    assert!((after.center().x - from.x - 600.0).abs() < 60.0 && after.min.y > 90.0, "{after:?}");
}

#[test]
fn a_menu_puts_things_there_and_takes_them_away() {
    let mut stage = Stage::new("menu", &[Thing::Note(1)]);
    stage.things.notes.note(3).text = "milk\neggs".into();
    let at = vec2(620.0, 330.0);
    let there = stage.ledger.there().to_vec();
    let (offers, one_more) = stage.things.offers(&stage.desktop.words, &there, at);
    let said: Vec<_> = offers.iter().map(|offer| (offer.thing, offer.text.as_str(), offer.is_there)).collect();
    assert_eq!(said[0], (Thing::Calendar, "Calendar", false));
    assert_eq!(said[4..], [(Thing::Note(1), "Note", true), (Thing::Note(3), "milk", false)]);
    assert!(one_more && offers.iter().all(|offer| !offer.is_off));

    let new = stage.things.does(Does::Turn(Thing::Calendar), at, &there).unwrap();
    stage.ledger.set(&[new]);
    stage.hear([]);
    assert!(stage.place(Thing::Calendar).contains(at));
    // The first number without a text that is not there.
    let new = stage.things.does(Does::NewNote, vec2(100.0, 100.0), &there).unwrap();
    assert_eq!(new.0, Thing::Note(2));
    let away = stage.things.does(Does::Turn(Thing::Note(1)), at, &there);
    assert_eq!(away, Some((Thing::Note(1), None)));
    let right = stage.hear([Event::PointerMoved(at), Event::SecondaryClick]);
    assert_eq!(right.menu, Some(Thing::Calendar));
}

#[test]
fn a_new_note_hears_the_next_letter_and_keeps_it() {
    let mut stage = Stage::new("write", &[]);
    let new = stage.things.does(Does::NewNote, vec2(300.0, 300.0), &[]).unwrap();
    stage.ledger.set(&[new]);
    stage.hear([Event::Focus(true)]);
    stage.hear([Event::Text("นม".into()), Event::Key(Key::Enter), Event::Text("ไข่".into())]);
    assert_eq!(stage.things.notes.note(1).text, "นม\nไข่");
    // A click beside it is enough, and so is taking it away.
    stage.click(vec2(900.0, 600.0));
    assert_eq!(fs::read_to_string(stage.disk.path("1.txt")).unwrap(), "นม\nไข่");
    let before = stage.ledger.set(&[(Thing::Note(1), None)]);
    stage.hear([]);
    assert!(stage.things.seats.is_empty() && stage.disk.path("1.txt").exists());
    stage.ledger.set(&before);
    stage.hear([]);
    assert_eq!(stage.things.notes.note(1).text, "นม\nไข่");
}

#[test]
fn nothing_blinks_when_the_keys_are_elsewhere() {
    let mut stage = Stage::new("blink", &[Thing::Note(1)]);
    stage.things.notes.note(1).text = "one\ntwo".into();
    stage.hear([Event::Focus(true)]);
    // Below the last line: the next letter goes to its end.
    stage.click(stage.place(Thing::Note(1)).max - vec2(20.0, 20.0));
    stage.hear([Event::Text("!".into())]);
    assert_eq!(stage.things.notes.note(1).text, "one\ntwo!");
    stage.hear([Event::Focus(false)]);
    assert!(stage.ctx.focus().is_none());
}

#[test]
fn nobody_is_asked_for_what_is_not_there() {
    let mut stage = Stage::new("topics", &[]);
    assert!(stage.things.topics() == [Topic::Shelf] && stage.things.bell().is_none());
    stage.ledger.set(&[(Thing::Music, Some(Mark(0, 0))), (Thing::Computer, Some(Mark(-1, -1)))]);
    stage.hear([]);
    assert!(stage.things.topics() == [Topic::Shelf, Topic::Music] && stage.things.bell().is_some());
    let music =
        Music { title: "ลาวดวงเดือน".into(), plays: true, can_play: true, ..Music::default() };
    stage.things.hear(State::Music(Some(music)));
    stage.hear([]);
    stage.ledger.set(&[(Thing::Computer, None)]);
    stage.hear([]);
    assert!(stage.things.bell().is_none());
}

#[test]
fn what_is_written_stays_when_nothing_is_drawn() {
    let mut stage = Stage::new("rest", &[Thing::Note(1)]);
    stage.things.notes.note(1).text = "a".into();
    stage.things.notes.change(1, stage.time);
    stage.things.rest();
    assert_eq!(fs::read_to_string(stage.disk.path("1.txt")).unwrap(), "a");
}
