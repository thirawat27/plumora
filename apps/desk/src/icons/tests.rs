//! Plays somebody at the desktop, without a screen.

use std::ffi::{OsStr, OsString};
use std::fs;

use alovira::context::Viewport;
use alovira::input::{Event, Key, Modifiers, Touch};
use alovira::text::TextEngine;
use alovira::{Context, Rect, Ui, Vec2, vec2};
use plumora_look::surface::{CarryEvent, Depth, Edges, Keys, Layer, ScreenId};
use plumora_look::{Ask, Desktop};

use super::acts::Does;
use super::files::read;
use super::places::Places;
use super::state::{Icons, Room};
use crate::testing::Disk;
use plumora_look::Light;

const AREA: Rect = Rect { min: Vec2 { x: 0.0, y: 0.0 }, max: Vec2 { x: 700.0, y: 500.0 } };

struct Stage {
    icons: Icons,
    ctx: Context,
    desktop: Desktop,
    disk: Disk,
    time: f64,
}

impl Stage {
    fn new(name: &str, files: &[&str]) -> Self {
        let disk = Disk::new(name);
        files.iter().for_each(|file| fs::write(disk.path(file), *file).unwrap());
        let mut icons = Icons::with(Places::default());
        icons.seen.folder = Some(disk.0.clone());
        icons.seen.files = read(&disk.0, &[]).unwrap();
        let mut stage =
            Self { icons, ctx: Context::new(TextEngine::new()), desktop: Desktop::new(&[]), disk, time: 0.0 };
        // Something can only be hit after it was seen.
        stage.hear([]);
        stage
    }

    /// Each thing in a picture of its own.
    fn hear(&mut self, events: impl IntoIterator<Item = Event>) {
        let edges = Edges { top: true, bottom: true, left: true, right: true };
        let (depth, keys, screen) = (Depth::Background, Keys::Clicked, ScreenId::default());
        let layer = Layer { name: "desk", screen, depth, edges, size: (0, 0), keeps: -1, keys };
        for event in events.into_iter().map(Some).chain([None]) {
            self.time += 0.02;
            let room = Room { free: AREA, taken: &[], light: &Light::default(), is_theirs: true, is_written: false };
            self.ctx.run(Viewport::new(AREA.size(), 1.0), self.time, event, |ctx| {
                Ui::root(ctx, |ui| self.icons.draw(ui, &layer, room, true, &mut self.desktop));
            });
        }
    }

    /// Waits for files that are on their way.
    fn come(&mut self) {
        while self.icons.coming.is_some() {
            self.hear([]);
        }
        self.icons.seen.files = read(&self.disk.0, &[]).unwrap();
        self.hear([]);
    }

    fn place(&self, name: &str) -> Vec2 {
        let own = |spot: &&super::state::Spot| self.icons.file(spot).is_some_and(|file| file.name == name);
        self.icons.spots.iter().find(own).unwrap().place.center()
    }

    fn click(&mut self, at: Vec2) {
        self.time += 1.0;
        self.hear([Event::PointerMoved(at), Event::PointerDown, Event::PointerUp]);
    }

    fn hold(&mut self, held: &str) {
        let is = |name| held.contains(name);
        let modifiers = Modifiers { shift: is("shift"), ctrl: is("ctrl"), command: is("ctrl"), alt: false };
        self.hear([Event::Modifiers(modifiers)]);
    }

    fn key(&mut self, held: &str, key: Key) {
        self.hold(held);
        self.hear([Event::Key(key)]);
        self.hold("");
    }

    fn chosen(&self) -> Vec<OsString> {
        self.icons.chosen.of(&self.icons.shown())
    }

    fn does(&mut self, does: Does) {
        self.ctx.run(Viewport::new(AREA.size(), 1.0), self.time, [], |ctx| {
            Ui::root(ctx, |ui| self.icons.does(ui, does, &mut self.desktop));
        });
        self.hear([]);
    }
}

#[test]
fn icons_are_chosen_with_the_pointer() {
    let mut stage = Stage::new("pointer", &["a", "b", "c", "d", "e"]);
    let [a, b, c] = ["a", "b", "c"].map(|name| stage.place(name));
    stage.click(b);
    assert_eq!(stage.chosen(), ["b"]);
    stage.hold("ctrl");
    stage.click(a);
    assert_eq!(stage.chosen(), ["a", "b"]);
    stage.click(b);
    stage.hold("shift");
    stage.click(c);
    assert_eq!(stage.chosen(), ["b", "c"]);
    stage.hold("");
    // One of several: they could have been taken together, but nobody pulled.
    stage.click(c);
    assert_eq!(stage.chosen(), ["c"]);
    stage.click(vec2(600.0, 400.0));
    assert!(stage.chosen().is_empty());
    // Around the first two.
    let from = vec2(690.0, b.y + 20.0);
    stage.hear([Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(a)]);
    assert_eq!(stage.chosen(), ["a", "b", "e"]);
    stage.hear([Event::PointerUp]);
    assert_eq!((stage.chosen().len(), stage.icons.asks()), (3, None));
}

#[test]
fn icons_are_chosen_with_the_keys() {
    let mut stage = Stage::new("keys", &["apple", "banana", "cherry", "citron", "date"]);
    stage.key("", Key::Down);
    assert_eq!(stage.chosen(), ["apple"]);
    stage.key("", Key::Down);
    stage.key("shift", Key::Down);
    assert_eq!(stage.chosen(), ["banana", "cherry"]);
    stage.key("", Key::End);
    assert_eq!(stage.chosen(), ["date"]);
    stage.key("ctrl", Key::Char('a'));
    assert_eq!(stage.chosen().len(), 5);
    stage.key("ctrl", Key::Char('c'));
    let all = ["apple", "banana", "cherry", "citron", "date"].map(|name| stage.disk.path(name)).to_vec();
    assert_eq!(stage.icons.asks(), Some(Ask::Copy(all)));
    stage.key("", Key::Escape);
    stage.hear([Event::Text("c".into()), Event::Text("i".into())]);
    assert_eq!(stage.chosen(), ["citron"]);
}

#[test]
fn icons_go_to_another_place_and_back() {
    let mut stage = Stage::new("carry", &["a", "b", "c"]);
    let (a, b) = (stage.place("a"), stage.place("b"));
    stage.click(a);
    stage.hold("ctrl");
    stage.click(b);
    stage.hold("");
    // Later, or it would be a double click.
    stage.time += 1.0;
    stage.hear([Event::PointerMoved(b), Event::PointerDown, Event::PointerMoved(b + vec2(3.0, 0.0))]);
    assert_eq!(stage.icons.asks(), None);
    stage.hear([Event::PointerMoved(b + vec2(20.0, 0.0))]);
    let Some(Ask::Carry(carried)) = stage.icons.asks() else { panic!("nothing is carried") };
    assert_eq!(carried.files, [stage.disk.path("b"), stage.disk.path("a")]);
    stage.hear([Event::PointerUp]);
    let to = b + vec2(300.0, 0.0);
    // The end can be told before the place.
    for event in [CarryEvent::Over(to.x, to.y), CarryEvent::Ended, CarryEvent::Dropped(to.x, to.y)] {
        stage.icons.carried(event, &mut stage.desktop);
        stage.hear([]);
    }
    assert!(stage.icons.carry.is_none());
    assert_eq!([stage.place("a").y, stage.place("b").y], [a.y, b.y]);
    assert!(stage.place("a").x > a.x + 200.0 && stage.place("b").x > b.x + 200.0);
    stage.key("ctrl", Key::Char('z'));
    assert_eq!([stage.place("a"), stage.place("b")], [a, b]);
    stage.key("ctrl shift", Key::Char('z'));
    assert!(stage.place("a").x > a.x + 200.0);
}

#[test]
fn a_finger_takes_an_icon_with_it() {
    let mut stage = Stage::new("finger", &["a", "b"]);
    let a = stage.place("a");
    let moved = |by| Event::Touch(Touch::Moved, a + vec2(by, 0.0));
    stage.hear([Event::Touch(Touch::Down, a), moved(4.0), moved(30.0)]);
    assert!(matches!(stage.icons.asks(), Some(Ask::Carry(_))));
    stage.hear([Event::Touch(Touch::Canceled, a)]);
    for event in [CarryEvent::Left, CarryEvent::Ended] {
        stage.icons.carried(event, &mut stage.desktop);
    }
    assert!(stage.icons.carry.is_none() && stage.place("a") == a);
    // One that rests opens the menu.
    stage.hear([Event::Touch(Touch::Down, a)]);
    stage.time += 0.6;
    stage.hear([]);
    assert!(stage.icons.popup().is_some());
    // Another touch beside it closes it.
    let beside = vec2(600.0, 400.0);
    stage.hear([Event::Touch(Touch::Up, a), Event::Touch(Touch::Down, beside), Event::Touch(Touch::Up, beside)]);
    assert!(stage.icons.popup().is_none());
}

#[test]
fn a_file_gets_another_name() {
    let mut stage = Stage::new("name", &["a.txt", "b.txt"]);
    let a = stage.place("a.txt");
    stage.click(a);
    stage.does(Does::Rename);
    stage.hear([Event::Text("b".into()), Event::Key(Key::Enter)]);
    // Another file has that name, so the field is still there and nothing has changed.
    assert!(stage.icons.naming.is_some());
    assert_eq!(fs::read_to_string(stage.disk.path("b.txt")).unwrap(), "b.txt");
    stage.hear([Event::Key(Key::Backspace), Event::Text("日本".into()), Event::Key(Key::Enter)]);
    assert!(stage.icons.naming.is_none());
    assert_eq!(fs::read_to_string(stage.disk.path("日本.txt")).unwrap(), "a.txt");
    assert_eq!((stage.place("日本.txt"), stage.chosen()), (a, vec!["日本.txt".into()]));
    stage.key("ctrl", Key::Char('z'));
    assert!(stage.disk.path("a.txt").exists() && !stage.disk.path("日本.txt").exists());
    // Whoever clicks beside a name that cannot be leaves it as it was.
    stage.icons.seen.files = read(&stage.disk.0, &[]).unwrap();
    stage.hear([]);
    stage.click(stage.place("a.txt"));
    stage.does(Does::Rename);
    stage.hear([Event::Text("b".into())]);
    stage.click(vec2(600.0, 400.0));
    assert!(stage.icons.naming.is_none() && stage.disk.path("a.txt").exists());
}

#[test]
fn a_new_folder_stands_where_somebody_clicked() {
    let mut stage = Stage::new("new", &["a"]);
    stage.icons.clicked = vec2(500.0, 300.0);
    stage.does(Does::NewFolder);
    let name = stage.icons.naming.as_ref().unwrap().name.clone();
    assert!(stage.disk.0.join(&name).is_dir());
    assert!(stage.place(name.to_str().unwrap()).distance(vec2(500.0, 300.0)) < 80.0);
    stage.hear([Event::Text("Work".into()), Event::Key(Key::Enter)]);
    assert!(stage.disk.path("Work").is_dir());
    assert_eq!(
        stage.icons.places.of(OsStr::new("Work")),
        stage.icons.grid.as_ref().map(|grid| grid.at(vec2(500.0, 300.0)))
    );
}

#[test]
fn a_new_shortcut_stands_where_somebody_clicked() {
    let mut stage = Stage::new("shortcut", &["a"]);
    let grid = stage.icons.grid.clone().unwrap();
    let cell = grid.at(vec2(500.0, 300.0));
    stage.icons.expected = Some((cell, stage.icons.names()));
    // Another file that comes first is none.
    fs::write(stage.disk.path("b"), "").unwrap();
    stage.icons.seen.files = read(&stage.disk.0, &[]).unwrap();
    stage.icons.place_expected();
    assert!(stage.icons.expected.is_some());
    std::os::unix::fs::symlink(stage.disk.path("a"), stage.disk.path("c")).unwrap();
    stage.icons.seen.files = read(&stage.disk.0, &[]).unwrap();
    stage.icons.place_expected();
    assert_eq!((stage.icons.places.of(OsStr::new("c")), stage.icons.expected.take()), (Some(cell), None));
    let is = |name: &str| stage.icons.is_shortcut(stage.icons.seen.files.iter().find(|it| it.name == name).unwrap());
    assert_eq!(["a", "b", "c"].map(is), [false, false, true]);
}

#[test]
fn many_files_leave_room_for_the_folder_with_the_others() {
    let names: Vec<String> = (0..60).map(|number| format!("file {number}")).collect();
    let mut stage = Stage::new("many", &names.iter().map(String::as_str).collect::<Vec<_>>());
    let cells = stage.icons.grid.clone().unwrap().cells().count();
    assert_eq!((stage.icons.spots.len(), stage.icons.shown().len()), (cells, cells - 1));
    assert!(stage.icons.spots.last().is_some_and(|spot| spot.file.is_none()));
    stage.key("", Key::End);
    stage.key("ctrl", Key::Char('a'));
    assert_eq!(stage.chosen().len(), cells - 1);
    // They are gone, and somebody lets go of one of them.
    stage.icons.seen.files.clear();
    fs::remove_dir_all(&stage.disk.0).unwrap();
    stage.icons.act(super::deeds::Deed::Place(Vec::new()), &stage.desktop);
    stage.icons.carried(CarryEvent::Dropped(1.0, 1.0), &mut stage.desktop);
    stage.hear([Event::PointerDown, Event::PointerUp]);
    assert!(stage.icons.spots.is_empty());
}

#[test]
fn sorting_can_be_taken_back() {
    let mut stage = Stage::new("order", &["a.txt", "b.png"]);
    let (a, b) = (stage.place("a.txt"), stage.place("b.png"));
    stage.does(Does::Sort(super::files::Order::Kind));
    assert_eq!((stage.place("a.txt"), stage.place("b.png")), (b, a));
    stage.does(Does::Undo);
    assert_eq!((stage.place("a.txt"), stage.place("b.png")), (a, b));
}

#[test]
fn copies_come_from_the_shelf_to_where_somebody_lets_go() {
    let mut stage = Stage::new("bring", &["a"]);
    let other = Disk::new("bring-from");
    fs::write(other.path("a"), "other").unwrap();
    let to = stage.place("a") + vec2(300.0, 0.0);
    // What is there already is not copied.
    stage.icons.take_copies(vec![stage.disk.path("a")], to);
    assert!(stage.icons.coming.is_none());
    stage.icons.take_copies(vec![other.path("a")], to);
    stage.come();
    let copy = stage.disk.path("a 2");
    assert_eq!(fs::read(&copy).unwrap(), b"other");
    assert!(other.path("a").exists());
    stage.icons.seen.files = read(&stage.disk.0, &[]).unwrap();
    stage.hear([]);
    assert!((stage.place("a 2").x - to.x).abs() < 60.0);
    assert!(stage.icons.history.can_undo());
}

#[test]
fn an_icon_goes_into_the_folder_on_which_somebody_lets_it_go() {
    let mut stage = Stage::new("into", &["a", "b"]);
    fs::create_dir(stage.disk.path("folder")).unwrap();
    stage.come();
    let (a, folder) = (stage.place("a"), stage.place("folder"));
    for (name, from) in [("a", a), ("folder", folder)] {
        stage.hear([Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(from + vec2(20.0, 0.0))]);
        stage.hear([Event::PointerUp]);
        assert!(stage.icons.carry.is_some(), "{name}");
        // The folder itself stays where it is.
        stage.icons.carried(CarryEvent::Dropped(folder.x, folder.y), &mut stage.desktop);
        stage.come();
    }
    assert!(stage.disk.path("folder/a").exists() && !stage.disk.path("a").exists());
    stage.does(Does::Undo);
    assert!(!stage.disk.path("folder/a").exists() && stage.disk.path("a").exists());
}

#[test]
fn files_of_other_programs_come_to_where_somebody_lets_go() {
    let mut stage = Stage::new("brought", &["a"]);
    let other = Disk::new("brought-from");
    for name in ["moves", "stays"] {
        fs::write(other.path(name), name).unwrap();
    }
    let to = stage.place("a") + vec2(300.0, 0.0);
    stage.icons.carried(CarryEvent::Over(to.x, to.y), &mut stage.desktop);
    stage.hear([]);
    stage.icons.take_brought(vec![other.path("moves")], true, Some(to));
    stage.come();
    assert!((stage.place("moves").x - to.x).abs() < 60.0 && !other.path("moves").exists());
    stage.icons.take_brought(vec![other.path("stays")], false, Some(to));
    stage.come();
    assert!(stage.disk.path("stays").exists() && other.path("stays").exists());
}

#[test]
fn files_are_cut_and_pasted() {
    let mut stage = Stage::new("paste", &["a"]);
    let other = Disk::new("paste-from");
    fs::write(other.path("b"), "b").unwrap();
    // Nobody has asked for it here.
    assert!(!stage.icons.take_pasted(&[other.path("b")], false));
    stage.key("ctrl", Key::Char('v'));
    assert_eq!(stage.icons.asks(), Some(Ask::Paste));
    assert!(stage.icons.take_pasted(&[other.path("b")], true));
    stage.come();
    assert_eq!(stage.icons.asks(), Some(Ask::EndCut));
    assert!(stage.disk.path("b").exists() && !other.path("b").exists());
    // A file beside itself is a copy.
    stage.click(stage.place("a"));
    stage.key("ctrl", Key::Char('x'));
    assert_eq!(stage.icons.asks(), Some(Ask::Cut(vec![stage.disk.path("a")])));
    stage.key("ctrl", Key::Char('v'));
    assert!(stage.icons.take_pasted(&[stage.disk.path("a")], false));
    stage.come();
    assert!(stage.disk.path("a 2").exists() && stage.disk.path("a").exists());
}
