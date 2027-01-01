use std::net::Ipv4Addr;

use alovira::access::{AccessNode, Role};
use alovira::context::Viewport;
use alovira::input::{Event, Key};
use alovira::text::TextEngine;
use alovira::{Context, Ui, vec2};
use plumora_look::words::{Language, Words};
use plumora_look::{Ask, Desktop, Program};

use super::{Job, LONG, Now, SIZE, Sending, Server, news, said};
use crate::server::Stand;

/// A window without a screen.
struct Seen {
    ctx: Context,
    time: f64,
    size: (f32, f32),
    desktop: Desktop,
}

impl Seen {
    fn new(language: &str, size: (f32, f32)) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        let mut ctx = Context::new(TextEngine::new());
        ctx.set_accessibility(true);
        Self { ctx, time: 0.0, size, desktop }
    }

    /// What a screen reader knows then.
    fn draw(&mut self, sending: &mut Sending, events: Vec<Event>) -> Vec<AccessNode> {
        self.time += 0.016;
        let port = Viewport::new(vec2(self.size.0, self.size.1), 1.0);
        let desktop = &mut self.desktop;
        let drawn = self.ctx.run(port, self.time, events, |ctx| Ui::root(ctx, |ui| sending.draw_window(ui, desktop)));
        drawn.access.unwrap_or_default()
    }
}

/// With an address of the computer itself.
fn open(takes: bool, words: &Words) -> Sending {
    let job =
        || if takes { Job::Takes("/nowhere".into()) } else { Job::Gives(vec![("/nowhere/a".into(), "a".into())]) };
    let server = Server::start(job(), said(words, takes), Ipv4Addr::LOCALHOST, LONG, |_| true, || {}).unwrap();
    Sending { now: Now::Runs(server), ..Sending::new(job()).unwrap() }
}

#[test]
fn everything_is_in_the_window_in_every_language() {
    for language in ["en", "th_TH.UTF-8", "ar_EG.UTF-8"] {
        for takes in [false, true] {
            let mut seen = Seen::new(language, (SIZE.0 as f32, SIZE.1 as f32));
            let mut sending = open(takes, &seen.desktop.words);
            seen.draw(&mut sending, Vec::new());
            let all = seen.draw(&mut sending, Vec::new());
            let foot = all.iter().filter(|node| node.role == Role::Button).map(|node| node.rect.min.y);
            let foot = foot.fold(f32::MAX, f32::min);
            let Now::Runs(server) = &sending.now else { unreachable!() };
            assert!(all.iter().any(|node| node.name.contains(&server.address())), "{language}: {all:?}");
            for node in all.iter().filter(|node| node.role != Role::Button) {
                let is = node.rect;
                assert!(is.min.x >= 0.0 && is.max.x <= seen.size.0 && is.max.y <= foot, "{language} {takes}: {node:?}");
            }
        }
    }
}

#[test]
fn the_keyboard_copies_the_address_and_closes_the_window() {
    let mut seen = Seen::new("en", (340.0, 320.0));
    let mut sending = open(false, &seen.desktop.words);
    let all = seen.draw(&mut sending, Vec::new());
    let names: Vec<_> = all.iter().filter(|node| node.role == Role::Button).map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["Close", "Copy the address"]);
    for _ in 0..3 {
        seen.draw(&mut sending, vec![Event::Key(Key::Tab)]);
        seen.draw(&mut sending, vec![Event::Key(Key::Enter)]);
        if sending.is_copied || sending.is_done {
            break;
        }
    }
    assert!(sending.is_copied || sending.is_done);
    let button = all.iter().find(|node| node.name == "Copy the address").unwrap().rect.center();
    for event in [Event::PointerMoved(button), Event::PointerDown, Event::PointerUp] {
        seen.draw(&mut sending, vec![event]);
    }
    assert!(matches!(sending.asks(), Some(Ask::CopyText(text)) if text.starts_with("http://127.0.0.1:")));
    sending.is_done = false;
    seen.draw(&mut sending, vec![Event::Key(Key::Escape)]);
    assert!(sending.is_done());
}

#[test]
fn it_says_what_has_happened() {
    let words = Words::of(Language::from_locale("C"));
    let say = |stand: &Stand, takes| news(stand, takes, 3, &words).unwrap_or_default();
    let mut stand = Stand::default();
    assert_eq!(say(&stand, false), "");
    stand.done = vec!["a".into(), "b".into()];
    assert_eq!(say(&stand, false), "2 of 3 files are on the phone.");
    assert_eq!(say(&stand, true), "“\u{2068}b\u{2069}” is in your downloads.");
    stand.failed = Some("c".into());
    assert!(say(&stand, true).contains("did not come through"));
}
