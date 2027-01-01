use std::time::Instant;

use alovira::context::Viewport;
use alovira::input::{Event, Key};
use alovira::text::TextEngine;
use alovira::{Context, Ui, vec2};
use plumora_look::link::*;
use plumora_look::settings::{Bar, Settings};
use plumora_look::surface::{Area, Look, Screen, ScreenId};
use plumora_look::words::{Language, Words};
use plumora_look::{Desktop, link};

use super::Panel;
use crate::status::Status;

struct Seen {
    ctx: Context,
    time: f64,
    size: (f32, f32),
    desktop: Desktop,
    status: Status,
    panel: Panel,
}

impl Seen {
    fn new(language: &str, size: (f32, f32)) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.settings = Settings::read("");
        desktop.words = Words::of(Language::from_locale(language));
        desktop.screens = vec![Screen { id: ScreenId::default(), name: "DP-1".into(), size: None }];
        let panel = Panel::new("DP-1".into());
        Self { ctx: Context::new(TextEngine::new()), time: 0.0, size, desktop, status: Status::default(), panel }
    }

    /// All that a computer can have.
    fn full(mut self) -> Self {
        let level = Level { loud: 40, is_silent: false };
        let output = |id: &str| Device { id: id.into(), name: id.into(), level, is_chosen: id == "Speaker" };
        self.status.sound.outputs = vec![output("Speaker"), output("Headphones")];
        let radio = Some(Radio { is_on: true, is_allowed: true });
        self.status.network = Network { is_there: true, radio, ..Network::default() };
        self.status.airplane = Some(false);
        let battery = Battery { level: 82, flow: Flow::Drains, minutes: Some(120), is_ups: false };
        let plans = vec![Plan::Saver, Plan::Balanced, Plan::Fast];
        self.status.power = Power { battery: Some(battery), plan: Some(Plan::Fast), plans, ..Power::default() };
        let place = Some(link::Place { at: 0, long: 200_000, time: 0, pace: 100, can_seek: true });
        let music = Music { title: "Song".into(), can_play: true, can_next: true, place, ..Music::default() };
        self.hear(State::Music(Some(music)));
        self.hear(State::Bluetooth(Bluetooth { is_there: true, is_on: Some(false), ..Bluetooth::default() }));
        self.hear(State::Screen(Some(Light { now: 5, most: 10 })));
        self
    }

    fn hear(&mut self, state: State) {
        self.panel.hear(&state);
    }

    fn known(mut self, count: u32) -> Self {
        let reply = Some(Reply::default());
        let notice = |number| Notice { number, title: "Ann".into(), reply: reply.clone(), ..Notice::default() };
        self.hear(State::Notices((0..count).map(notice).collect()));
        self.hear(State::NoticeStand(NoticeStand { is_ours: true, ..NoticeStand::default() }));
        if self.panel.music.is_none() {
            self.hear(State::Music(None));
            self.hear(State::Screen(None));
            self.hear(State::Bluetooth(Bluetooth::default()));
        }
        self
    }

    fn draw(&mut self, events: Vec<Event>) -> (Look, bool) {
        let mut seen = (Look::default(), false);
        self.time += 0.016;
        let Self { ctx, time, size, desktop, status, panel } = self;
        ctx.run(Viewport::new(vec2(size.0, size.1), 1.0), *time, events, |ctx| {
            Ui::root(ctx, |ui| {
                let (look, is_done) = panel.draw(ui, desktop, &[Bar::default()], status);
                seen = (look, seen.1 || is_done);
            });
        });
        seen
    }

    /// Where the panel is.
    fn place(&mut self) -> Area {
        self.draw(Vec::new());
        whole(&self.draw(Vec::new()).0)
    }

    fn key(&mut self, key: Key) -> bool {
        self.draw(vec![Event::Key(key)]).1
    }
}

/// The round corners are areas of their own.
fn whole(look: &Look) -> Area {
    let all = &look.blurred;
    let (x, y) = (all.iter().map(|it| it.x).min().unwrap(), all.iter().map(|it| it.y).min().unwrap());
    let right = all.iter().map(|it| it.x + it.width).max().unwrap();
    Area::new(x, y, right - x, all.iter().map(|it| it.y + it.height).max().unwrap() - y)
}

#[test]
fn it_waits_a_moment_for_what_it_has_to_know() {
    let mut seen = Seen::new("en", (1366.0, 768.0));
    // Getting the letters ready can take longer than the moment itself.
    seen.panel.began = Instant::now();
    assert!(seen.draw(Vec::new()).0.blurred.is_empty());
    let mut seen = seen.known(0);
    assert!(!seen.draw(Vec::new()).0.blurred.is_empty());
    // One without any answer opens as well.
    let mut alone = Seen::new("en", (1366.0, 768.0));
    std::thread::sleep(super::WAIT);
    assert!(!alone.draw(Vec::new()).0.blurred.is_empty());
}

#[test]
fn it_fits_on_every_screen_and_stands_beside_the_clock() {
    for size in [(1920.0, 1080.0), (1366.0, 768.0), (1024.0, 600.0), (700.0, 500.0), (320.0, 240.0)] {
        for language in ["en", "th", "ar"] {
            let mut seen = Seen::new(language, size).full().known(12);
            let place = seen.place();
            let (wide, high) = (size.0 as i32, size.1 as i32);
            assert!(place.x >= 10 && place.y >= 10, "{size:?} {place:?}");
            assert!(place.x + place.width <= wide - 10 && place.y + place.height == high - 76, "{size:?} {place:?}");
            assert_eq!(place.x == 10, language == "ar" || size.0 < 400.0, "{size:?} {place:?}");
        }
    }
}

#[test]
fn what_the_computer_does_not_have_needs_no_room() {
    let bare = Seen::new("en", (700.0, 2000.0)).known(0).place();
    let full = Seen::new("en", (700.0, 2000.0)).full().known(0).place();
    assert!(full.height > bare.height + 300, "{full:?} {bare:?}");
}

#[test]
fn escape_and_a_click_elsewhere_close_it() {
    let mut seen = Seen::new("en", (1366.0, 768.0)).full().known(1);
    let place = seen.place();
    assert!(
        !seen.draw(vec![Event::PointerMoved(vec2(place.x as f32 + 3.0, place.y as f32 + 3.0)), Event::PointerDown]).1
    );
    seen.draw(vec![Event::PointerUp]);
    assert!(seen.draw(vec![Event::PointerMoved(vec2(20.0, 20.0)), Event::PointerDown]).1);
    seen.draw(vec![Event::PointerUp]);
    assert!(seen.key(Key::Escape));
}

#[test]
fn the_keys_reach_everything() {
    let mut seen = Seen::new("en", (1366.0, 768.0)).full().known(2);
    seen.place();
    let mut all = Vec::new();
    for _ in 0..200 {
        seen.key(Key::Tab);
        let focus = seen.ctx.focus().expect("the first Tab reaches something");
        if all.contains(&focus) {
            break;
        }
        all.push(focus);
    }
    // Two radios with their pages, two switches, the sound with its device and its page, the light, the battery with its
    // page and three plans, the music with a place and two buttons, two notices with three things, and the month with two.
    assert!(all.len() >= 27, "only {}", all.len());
    // From the top of the left column the arrows reach the other one, and the bottom.
    seen.ctx.set_focus(None);
    seen.key(Key::Down);
    let first = seen.ctx.focus();
    assert!(first.is_some());
    let mut last = first;
    (0..30).for_each(|_| {
        seen.key(Key::Down);
        last = seen.ctx.focus();
    });
    assert_ne!(first, last);
}

#[test]
fn an_answer_is_left_before_the_panel() {
    let mut seen = Seen::new("en", (1366.0, 768.0)).known(1);
    let place = seen.place();
    // The only button of the notice, below the head of the list.
    let at = vec2((place.x + place.width - 200) as f32, (place.y + 14 + 38 + 76) as f32);
    seen.draw(vec![Event::PointerMoved(at)]);
    seen.draw(vec![Event::PointerDown]);
    seen.draw(vec![Event::PointerUp, Event::Focus(true)]);
    assert!(seen.panel.reply.is_some());
    seen.draw(vec![Event::Text("yes".into())]);
    assert_eq!(seen.panel.reply.as_ref().unwrap().field.text(), "yes");
    assert!(!seen.key(Key::Escape) && seen.panel.reply.is_none());
    assert!(seen.key(Key::Escape));
}

#[test]
fn a_notice_that_goes_takes_its_answer_along() {
    let mut seen = Seen::new("en", (1366.0, 768.0)).known(1);
    seen.place();
    seen.panel.reply = Some(crate::answers::Reply::new(0));
    seen.hear(State::Notices(Vec::new()));
    assert!(seen.panel.reply.is_none());
}

#[test]
fn the_arrows_go_all_the_way_down_where_it_scrolls() {
    let mut seen = Seen::new("en", (720.0, 600.0)).full().known(2);
    seen.place();
    let mut all = Vec::new();
    for _ in 0..16 {
        seen.key(Key::Down);
        (0..30).for_each(|_| drop(seen.draw(Vec::new())));
        all.push(seen.ctx.focus());
    }
    all.dedup();
    assert!(all.len() >= 12, "{}", all.len());
}

#[test]
fn a_day_shows_what_is_planned_and_escape_goes_back_one_by_one() {
    let mut seen = Seen::new("en", (1366.0, 768.0)).full().known(0);
    let today = plumora_look::words::now().date();
    let from = today.to_datetime(jiff::civil::time(0, 0, 0, 0));
    let is = Draft { title: "Tea".into(), from, until: from, is_whole: false, repeats: Repeat::Daily, reminder: None };
    let it = Happening { event: EventId::default(), place: String::new(), is };
    let first = today.first_of_month().checked_sub(jiff::ToSpan::days(7)).unwrap();
    let until = today.last_of_month().checked_add(jiff::ToSpan::days(14)).unwrap();
    seen.hear(State::Days(Days { from: first, until, all: vec![it], trouble: String::new() }));
    let place = seen.place();
    let click = |seen: &mut Seen, x: f32, y: f32| {
        // Measured from the lower right corner, where the month is.
        let at = vec2((place.x + place.width) as f32 - 14.0 - x, (place.y + place.height) as f32 - 14.0 - y);
        seen.draw(vec![Event::PointerMoved(at)]);
        seen.draw(vec![Event::PointerDown]);
        seen.draw(vec![Event::PointerUp]);
        seen.draw(Vec::new());
    };
    // Some day in the third week, the button for a new event, and the day in its form.
    click(&mut seen, 180.0, 110.0);
    click(&mut seen, 26.0, 228.0);
    click(&mut seen, 260.0, 150.0);
    assert_eq!(seen.panel.plans.is_open(), (true, true, true));
    for is in [(true, true, false), (true, false, false), (false, false, false)] {
        assert!(!seen.key(Key::Escape));
        assert_eq!(seen.panel.plans.is_open(), is);
    }
    // What was written in a form that somebody has left with Escape is there again.
    click(&mut seen, 180.0, 110.0);
    click(&mut seen, 26.0, 228.0);
    seen.draw(vec![Event::Text("Dentist".into())]);
    assert_eq!(seen.panel.plans.title(), Some("Dentist"));
    // The first one leaves the field, and the next one the form.
    for is in [Some("Dentist"), None] {
        assert!(!seen.key(Key::Escape));
        assert_eq!(seen.panel.plans.title(), is);
    }
    click(&mut seen, 26.0, 228.0);
    assert_eq!(seen.panel.plans.title(), Some("Dentist"));
    for _ in 0..3 {
        assert!(!seen.key(Key::Escape));
    }
    assert!(seen.key(Key::Escape));
}

#[test]
fn another_calendar_has_its_place_below_the_days() {
    for (language, name) in [("en", "chinese"), ("th", "thai"), ("ar", "islamic")] {
        for size in [(1366.0, 768.0), (800.0, 480.0)] {
            let mut seen = Seen::new(language, size).full().known(3);
            let usual = seen.place();
            seen.desktop.settings = Settings::read(&format!("[time]\nsecond_calendar = \"{name}\"\n"));
            let place = seen.place();
            assert!(place.height >= usual.height, "{name} {size:?}");
            assert!(place.y >= 0 && place.y + place.height <= size.1 as i32, "{name} {size:?}");
        }
    }
}
