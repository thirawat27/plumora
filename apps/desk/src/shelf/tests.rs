//! Plays somebody at the shelf, without a screen.

use std::fs;
use std::time::{Duration, Instant};

use alovira::context::Viewport;
use alovira::input::{Event, Key, Modifiers};
use alovira::text::TextEngine;
use alovira::{Context, Rect, Ui, Vec2, rect, vec2};
use plumora_look::surface::{Brought, CarryEvent, Keys, Layer, Look, Screen, ScreenId, Thing};
use plumora_look::{Ask, Desktop};

use super::sheet::Sheet;
use super::state::{PANEL, Shelf};
use crate::testing::Disk;

const AREA: Rect = Rect { min: Vec2 { x: 0.0, y: 0.0 }, max: Vec2 { x: 324.0, y: 800.0 } };

struct Stage {
    shelf: Shelf,
    ctx: Context,
    desktop: Desktop,
    disk: Disk,
    time: f64,
    look: Look,
}

impl Stage {
    fn new(name: &str) -> Self {
        let disk = Disk::new(name);
        let mut desktop = Desktop::new(&[]);
        desktop.screens = vec![Screen { id: ScreenId::default(), name: "A".into(), size: None }];
        let shelf = Shelf::with(Some(disk.path("state")));
        Self { shelf, ctx: Context::new(TextEngine::new()), desktop, disk, time: 0.0, look: Look::default() }
    }

    fn files(&mut self, names: &[&str]) {
        names.iter().for_each(|name| fs::write(self.disk.path(name), *name).unwrap());
        let files = names.iter().map(|name| self.disk.path(name)).collect();
        self.shelf.add_files(files);
        self.hear([]);
    }

    fn strip(&self) -> Layer {
        self.shelf.layers(&self.desktop).into_iter().next().unwrap()
    }

    fn panel(&self) -> Option<Layer> {
        self.shelf.layers(&self.desktop).into_iter().find(|layer| layer.name == PANEL)
    }

    /// Each thing in a picture of its own.
    fn hear(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in [Event::Focus(true)].into_iter().chain(events).map(Some).chain([None]) {
            self.time += 0.1;
            self.ctx.run(Viewport::new(AREA.size(), 1.0), self.time, event, |ctx| {
                Ui::root(ctx, |ui| self.look = self.shelf.draw(ui, &self.desktop));
            });
        }
    }

    fn key(&mut self, held: &str, key: Key) {
        let is_ctrl = held == "ctrl";
        let modifiers = Modifiers { ctrl: is_ctrl, command: is_ctrl, shift: held == "shift", alt: false };
        self.hear([Event::Modifiers(modifiers), Event::Key(key), Event::Modifiers(Modifiers::default())]);
    }

    fn click(&mut self, at: Vec2) {
        self.time += 1.0;
        self.hear([Event::PointerMoved(at), Event::PointerDown, Event::PointerUp]);
    }

    fn sheet(&self) -> Rect {
        Sheet::new(AREA, self.shelf.store.items.len(), false).panel
    }

    /// The middle of a row.
    fn row(&self, number: usize) -> Vec2 {
        self.sheet().min + vec2(150.0, 60.0 + 56.0 * number as f32 + 28.0)
    }

    fn titles(&self) -> Vec<&str> {
        self.shelf.store.items.iter().map(|item| item.title.as_str()).collect()
    }
}

#[test]
fn it_comes_when_something_is_pulled_to_the_edge_and_goes_by_itself() {
    let mut stage = Stage::new("shelf-comes");
    let strip = stage.strip();
    assert_eq!((strip.size, strip.keys, stage.panel()), ((1, 0), Keys::Never, None));
    stage.shelf.carried(&strip, CarryEvent::Over(0.0, 400.0), &[]);
    let panel = stage.panel().unwrap();
    // Whoever writes goes on with it.
    assert_eq!(panel.keys, Keys::Clicked);
    stage.hear([]);
    stage.shelf.carried(&strip, CarryEvent::Left, &[]);
    stage.shelf.carried(&panel, CarryEvent::Over(50.0, 400.0), &[]);
    let long_ago = Instant::now().checked_sub(Duration::from_secs(1));
    stage.shelf.open.as_mut().unwrap().until = long_ago.unwrap();
    stage.hear([]);
    assert!(stage.panel().is_some());
    stage.shelf.carried(&panel, CarryEvent::Left, &[]);
    stage.hear([]);
    assert!(stage.panel().is_some());
    stage.shelf.open.as_mut().unwrap().until = long_ago.unwrap();
    stage.hear([]);
    assert!(stage.panel().is_none());
}

#[test]
fn what_others_bring_lies_there_the_next_time() {
    let mut stage = Stage::new("shelf-brings");
    let brought = |files, thing| Brought { files, thing, at: (0.0, 0.0), moves: false };
    stage.shelf.take(brought(Vec::new(), Some(Thing::Text("Hello you".into()))), &stage.desktop);
    stage.shelf.take(brought(vec![stage.disk.path("a")], None), &stage.desktop);
    assert_eq!(stage.titles(), ["Hello you", "a"]);
    stage.hear([]);
    stage.shelf.close();
    assert!(stage.titles().is_empty());
    stage.shelf.turn(&stage.desktop);
    assert_eq!(stage.titles(), ["Hello you", "a"]);
    assert_eq!(stage.panel().unwrap().keys, Keys::Always);
    stage.shelf.turn(&stage.desktop);
    assert!(stage.panel().is_none());
}

#[test]
fn one_or_all_are_pulled_out() {
    let mut stage = Stage::new("shelf-out");
    stage.shelf.turn(&stage.desktop);
    stage.files(&["a", "b", "c"]);
    let (from, far) = (stage.row(1), vec2(40.0, 0.0));
    stage.hear([Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(from - far)]);
    let Some(Ask::Carry(carried)) = stage.shelf.asks() else { panic!("nothing is carried") };
    assert_eq!((carried.files, carried.stays, carried.thing), (vec![stage.disk.path("b")], true, None));
    stage.hear([Event::PointerUp]);
    let layer = stage.panel().unwrap();
    // Where it came from it is already.
    stage.shelf.carried(&layer, CarryEvent::Dropped(9.0, 9.0), &[stage.disk.path("b")]);
    stage.shelf.carried(&layer, CarryEvent::Ended, &[]);
    assert_eq!(stage.titles(), ["a", "b", "c"]);
    let all = stage.sheet().min + vec2(60.0, stage.sheet().height() - 30.0);
    stage.time += 1.0;
    stage.hear([Event::PointerMoved(all), Event::PointerDown, Event::PointerMoved(all + vec2(0.0, 12.0))]);
    let Some(Ask::Carry(carried)) = stage.shelf.asks() else { panic!("nothing is carried") };
    assert_eq!(carried.files, ["a", "b", "c"].map(|name| stage.disk.path(name)));
}

#[test]
fn a_text_goes_out_as_a_text() {
    let mut stage = Stage::new("shelf-text");
    stage.shelf.turn(&stage.desktop);
    let text = Thing::Text("Hello\nyou".into());
    stage.shelf.store.add_thing(&text, ("Text", "Picture")).unwrap();
    stage.hear([]);
    let from = stage.row(0);
    stage.hear([Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(from + vec2(20.0, 0.0))]);
    let Some(Ask::Carry(carried)) = stage.shelf.asks() else { panic!("nothing is carried") };
    assert_eq!((carried.thing, carried.files.len()), (Some(text), 1));
    stage.hear([Event::PointerUp]);
    stage.key("ctrl", Key::Char('c'));
    assert_eq!(stage.shelf.asks(), Some(Ask::CopyText("Hello\nyou".into())));
}

#[test]
fn another_layer_reads_its_photos_again() {
    let mut stage = Stage::new("shelf-photos");
    stage.shelf.turn(&stage.desktop);
    stage.files(&["a.png"]);
    assert!(stage.shelf.photos.is_some());
    let before = stage.panel().unwrap();
    let nothing = Brought { files: Vec::new(), thing: None, at: (0.0, 0.0), moves: false };
    stage.shelf.take(nothing, &stage.desktop);
    assert!(!stage.panel().unwrap().is_same(&before) && stage.shelf.photos.is_none());
}

#[test]
fn everything_goes_with_the_keys() {
    let mut stage = Stage::new("shelf-keys");
    stage.shelf.turn(&stage.desktop);
    stage.files(&["a", "b", "c"]);
    stage.key("", Key::Down);
    stage.key("shift", Key::Down);
    stage.key("ctrl", Key::Char('c'));
    assert_eq!(stage.shelf.asks(), Some(Ask::Copy(vec![stage.disk.path("a"), stage.disk.path("b")])));
    stage.key("", Key::Delete);
    assert_eq!(stage.titles(), ["c"]);
    assert!(stage.disk.path("a").exists());
    stage.key("ctrl", Key::Char('v'));
    assert_eq!(stage.shelf.asks(), Some(Ask::Paste));
    stage.key("", Key::Escape);
    assert!(stage.panel().is_none());
    assert_eq!(stage.look.input, Some(Vec::new()));
}

#[test]
fn a_cross_takes_one_away_and_saved_texts_are_asked_for() {
    let mut stage = Stage::new("shelf-cross");
    stage.shelf.turn(&stage.desktop);
    stage.files(&["a", "b"]);
    let cross = |stage: &Stage| stage.row(0) + vec2(117.0, 0.0);
    stage.click(cross(&stage));
    assert_eq!(stage.titles(), ["b"]);
    assert_eq!(stage.shelf.chosen.count(), 0);
    stage.shelf.store.add_thing(&Thing::Text("x".into()), ("Text", "Picture")).unwrap();
    stage.hear([]);
    let clear = |stage: &Stage| stage.sheet().min + vec2(230.0, stage.sheet().height() - 30.0);
    stage.click(clear(&stage));
    assert_eq!(stage.titles().len(), 2);
    stage.click(clear(&stage));
    assert!(stage.titles().is_empty());
}

#[test]
fn a_saved_text_that_somebody_has_moved_away_is_gone() {
    let mut stage = Stage::new("shelf-gone");
    stage.shelf.turn(&stage.desktop);
    stage.files(&["a"]);
    stage.shelf.store.add_thing(&Thing::Text("x".into()), ("Text", "Picture")).unwrap();
    fs::remove_file(&stage.shelf.store.items[1].path).unwrap();
    fs::remove_file(stage.disk.path("a")).unwrap();
    stage.shelf.look();
    while stage.shelf.hear() {}
    // A disk may only be away for a while.
    assert_eq!(stage.titles(), ["a"]);
    assert!(stage.shelf.is_missing(&stage.shelf.store.items[0]));
}

#[test]
fn the_strip_leaves_the_corners_free_and_the_panel_fits() {
    let look = Shelf::strip(rect(0.0, 0.0, 1.0, 1000.0));
    let middle = look.input.unwrap()[0];
    assert_eq!((middle.y, middle.height, middle.width), (200, 600, 1));
    for high in [1.0, 300.0, 800.0] {
        for rows in [0, 1, 200] {
            let panel = Sheet::new(rect(0.0, 0.0, 324.0, high), rows, true).panel;
            assert!(panel.height() >= 1.0 && (high < 30.0 || panel.max.y <= high && panel.min.y >= 0.0), "{panel:?}");
        }
    }
}
