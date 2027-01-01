use std::time::{Duration, Instant};

use alovira::context::Viewport;
use alovira::input::{Event, Key, Modifiers};
use alovira::text::TextEngine;
use alovira::{Context, Ui, Vec2, rect, vec2};
use plumora_look::surface::{Keys, Layer, Look, Screen, ScreenId};
use plumora_look::words::{Language, Words};
use plumora_look::{Desktop, Program};

use super::{ALL, FOLDS, Live, MARKS, TOOLS, lies};
use crate::bar::{HIGH, Tool};
use crate::marks::{Mark, Shape};

const WIDE: f32 = 1024.0;
const LONG: f32 = 600.0;

/// Both layers as somebody sees them, without a screen.
struct Seen {
    marks: Context,
    tools: Context,
    time: f64,
    desktop: Desktop,
    live: Live,
}

impl Seen {
    fn new(language: &str) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        desktop.screens = vec![Screen { id: ScreenId::default(), name: "eDP-1".into(), size: None }];
        let live = Live::new(ScreenId::default()).unwrap();
        let context = || Context::new(TextEngine::new());
        let mut seen = Self { marks: context(), tools: context(), time: 0.0, desktop, live };
        // Until it has come.
        (0..40).for_each(|_| _ = seen.on(TOOLS, Vec::new()));
        seen
    }

    fn layer(&self, name: &str) -> Layer {
        self.live.layers(&self.desktop).into_iter().find(|layer| layer.name == name).unwrap()
    }

    fn on(&mut self, name: &str, events: Vec<Event>) -> Look {
        self.time += 0.016;
        let (layer, mut look) = (self.layer(name), Look::default());
        let Self { marks, tools, time, desktop, live } = self;
        let context = if name == MARKS { marks } else { tools };
        context.run(Viewport::new(vec2(WIDE, LONG), 1.0), *time, events, |ctx| {
            Ui::root(ctx, |ui| look = live.draw(&layer, ui, desktop));
        });
        look
    }

    fn pull(&mut self, name: &str, from: Vec2, to: Vec2) {
        for event in [Event::PointerMoved(from), Event::PointerDown, Event::PointerMoved(to), Event::PointerUp] {
            self.on(name, vec![event]);
        }
    }

    fn click(&mut self, at: Vec2) {
        self.pull(TOOLS, at, at);
    }

    fn press(&mut self, key: Key) {
        self.on(TOOLS, vec![Event::Key(key)]);
    }

    fn hold(&mut self, ctrl: bool, shift: bool) {
        self.on(TOOLS, vec![Event::Modifiers(Modifiers { ctrl, command: ctrl, shift, ..Modifiers::default() })]);
    }

    fn drawn(&self) -> Vec<Mark> {
        self.live.ink.shown(Instant::now()).collect()
    }

    /// Where the tools are, for the window manager.
    fn place(&mut self) -> alovira::Rect {
        let look = self.on(TOOLS, Vec::new());
        let [area] = look.input.unwrap()[..] else { panic!("one place") };
        rect(area.x as f32, area.y as f32, area.width as f32, area.height as f32)
    }
}

#[test]
fn each_tool_has_its_key_and_draws() {
    let mut seen = Seen::new("en");
    let (from, to) = (vec2(100.0, 100.0), vec2(300.0, 150.0));
    for ((tool, ..), digit) in ALL.iter().zip('1'..) {
        seen.press(Key::Char(digit));
        assert_eq!(seen.live.stand.tool, *tool);
        seen.pull(MARKS, from, to);
    }
    let shapes: Vec<Shape> = seen.drawn().into_iter().map(|mark| mark.shape).collect();
    let all = [
        Shape::Pen(vec![from, to]),
        Shape::Marker(from, to),
        Shape::Line(from, to),
        Shape::Arrow(from, to),
        Shape::Box(from, to),
        Shape::Ellipse(from, to),
    ];
    // The light draws nothing.
    assert_eq!(shapes, all);
}

/// The layer hears only what is written there, and the desktop knows which key it was.
#[test]
fn a_tool_has_its_key_in_every_layout() {
    let mut seen = Seen::new("th");
    seen.desktop.number = Some(4);
    seen.press(Key::Char('ภ'));
    assert_eq!((seen.live.stand.tool, seen.desktop.number), (ALL[3].0, None));
    seen.press(Key::Char('ภ'));
    seen.desktop.number = Some(9);
    seen.press(Key::Char('ต'));
    assert_eq!(seen.live.stand.tool, ALL[3].0);
}

#[test]
fn shift_makes_it_round_and_escape_leaves_what_is_begun_first() {
    let mut seen = Seen::new("en");
    seen.press(Key::Char('6'));
    seen.hold(false, true);
    seen.pull(MARKS, vec2(100.0, 100.0), vec2(200.0, 130.0));
    assert_eq!(seen.drawn()[0].shape, Shape::Ellipse(vec2(100.0, 100.0), vec2(200.0, 200.0)));
    for event in [Event::PointerMoved(vec2(50.0, 50.0)), Event::PointerDown, Event::PointerMoved(vec2(90.0, 90.0))] {
        seen.on(MARKS, vec![event]);
    }
    seen.press(Key::Escape);
    assert!(!seen.live.is_done());
    seen.on(MARKS, vec![Event::PointerUp]);
    assert_eq!(seen.drawn().len(), 1);
    seen.press(Key::Escape);
    assert!(seen.live.is_done());
}

#[test]
fn marks_are_taken_back_with_keys() {
    let mut seen = Seen::new("en");
    seen.pull(MARKS, vec2(100.0, 100.0), vec2(300.0, 150.0));
    seen.pull(MARKS, vec2(100.0, 200.0), vec2(300.0, 250.0));
    let count = |seen: &mut Seen, key| {
        seen.press(key);
        seen.drawn().len()
    };
    seen.hold(true, false);
    assert_eq!(count(&mut seen, Key::Char('z')), 1);
    assert_eq!(count(&mut seen, Key::Char('y')), 2);
    assert_eq!(count(&mut seen, Key::Delete), 0);
    assert_eq!(count(&mut seen, Key::Char('z')), 2);
    seen.hold(true, true);
    seen.hold(true, false);
    assert_eq!(count(&mut seen, Key::Char('z')), 1);
    seen.hold(true, true);
    assert_eq!(count(&mut seen, Key::Char('z')), 2);
}

#[test]
fn the_computer_can_be_used_while_the_marks_stay() {
    for language in ["en", "ar"] {
        let mut seen = Seen::new(language);
        seen.pull(MARKS, vec2(100.0, 100.0), vec2(300.0, 150.0));
        assert_eq!((seen.on(MARKS, Vec::new()).input, seen.layer(TOOLS).keys), (None, Keys::Always));
        // Beside the line before the last two buttons.
        let bar = seen.place();
        let from_end = FOLDS + 18.0 + 11.0 + 18.0;
        let at = if language == "ar" { bar.min.x + from_end } else { bar.max.x - from_end };
        seen.click(vec2(at, bar.center().y));
        assert!(seen.live.is_used, "{language}");
        // Every click goes to what is below, but not those on the tools.
        assert_eq!((seen.on(MARKS, Vec::new()).input, seen.layer(TOOLS).keys), (Some(Vec::new()), Keys::Never));
        assert_eq!((seen.layer(MARKS).keys, seen.drawn().len()), (Keys::Never, 1));
        let small = seen.place();
        assert!(small.width() < 0.5 * bar.width() && small.height() == HIGH, "{small:?}");
        // The same button, which says it now.
        let at = if language == "ar" { small.max.x - 60.0 } else { small.min.x + 60.0 };
        seen.click(vec2(at, small.center().y));
        assert!(!seen.live.is_used && seen.place() == bar, "{language}");
    }
}

#[test]
fn the_tools_become_a_small_button_that_can_be_moved() {
    for language in ["en", "ar"] {
        let mut seen = Seen::new(language);
        let bar = seen.place();
        let folds = if language == "ar" { bar.min.x + FOLDS } else { bar.max.x - FOLDS };
        let at = vec2(folds, bar.center().y);
        seen.click(at);
        let small = seen.place();
        assert!(seen.live.is_folded && small.width() == HIGH && small.center().distance(at) < 1.0, "{small:?}");
        seen.pull(TOOLS, at, vec2(500.0, 200.0));
        let moved = seen.place();
        assert!(seen.live.is_folded && moved.center().distance(vec2(500.0, 200.0)) < 1.5, "{moved:?}");
        // Nobody can lose it.
        seen.pull(TOOLS, moved.center(), vec2(3000.0, -50.0));
        let corner = seen.place();
        assert_eq!((corner.max.x, corner.min.y), (WIDE - 8.0, 8.0));
        seen.click(corner.center());
        assert!(!seen.live.is_folded);
        let bar = seen.place();
        assert!(bar.min.x >= 8.0 && bar.max.x <= WIDE - 8.0, "{bar:?}");
    }
}

#[test]
fn the_bar_has_room_on_a_small_screen_and_moves() {
    for language in ["en", "th", "ar"] {
        let mut seen = Seen::new(language);
        let bar = seen.place();
        assert!(bar.min.x >= 8.0 && bar.max.x <= WIDE - 8.0, "{language}: {bar:?}");
        let grip = if language == "ar" { bar.max.x - 14.0 } else { bar.min.x + 14.0 };
        let from = vec2(grip, bar.center().y);
        seen.pull(TOOLS, from, from + vec2(10.0, -200.0));
        assert_eq!(seen.place().min, bar.min + vec2(10.0, -200.0));
        seen.hold(true, false);
        seen.press(Key::Down);
        assert_eq!(seen.place().min, bar.min + vec2(10.0, -168.0));
    }
}

#[test]
fn marks_go_away_when_somebody_wants_that() {
    let mut seen = Seen::new("en");
    let long_ago = Instant::now() - Duration::from_secs(60);
    seen.live.ink.set_fades(true, long_ago);
    let mark = Mark { shape: Shape::Box(vec2(0.0, 0.0), vec2(9.0, 9.0)), color: [0; 3], thick: 4.0 };
    seen.live.ink.add(mark, long_ago);
    seen.on(MARKS, Vec::new());
    assert!(seen.drawn().is_empty() && !seen.live.stand.can_undo);
    assert_eq!(seen.live.stand.tool, Tool::Pen);
    assert!(seen.live.listen(&mut seen.desktop), "the tools have to hear it");
}

#[test]
fn it_goes_to_another_screen_when_its_own_is_gone() {
    let mut seen = Seen::new("en");
    assert_eq!(seen.live.layers(&seen.desktop).len(), 2);
    seen.desktop.screens.clear();
    assert!(seen.live.layers(&seen.desktop).is_empty());
}

#[test]
fn the_tools_lie_where_somebody_has_put_them() {
    let (all, size) = (rect(0.0, 0.0, 1000.0, 600.0), vec2(400.0, 48.0));
    assert_eq!(lies(None, size, 62.0, false, all), rect(300.0, 480.0, 400.0, 48.0));
    let spot = Some(vec2(700.0, 100.0));
    assert_eq!(lies(spot, size, 62.0, false, all), rect(362.0, 76.0, 400.0, 48.0));
    assert_eq!(lies(spot, size, 62.0, true, all), rect(592.0, 76.0, 400.0, 48.0));
    // On a screen that is narrower than they are, their beginning is seen.
    assert_eq!(lies(None, vec2(1200.0, 48.0), 62.0, false, all).min.x, 8.0);
}
