//! Somebody far away uses a window.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use plumora_surface::Distant;

use crate::support::{Heard, Manager, until};

const LEFT: u32 = 0x110;

fn hear(heard: &Receiver<Heard>, mut is: impl FnMut(Heard) -> bool) {
    let end = Instant::now() + Duration::from_secs(8);
    let mut all = Vec::new();
    while let Ok(one) = heard.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if is(one) {
            return;
        }
        all.push(one);
    }
    panic!("it does not come: {all:?}");
}

/// Goes over the window until the pointer is on it. Nobody knows where it lies.
fn find(distant: &Distant, screen: plumora_surface::ScreenId, heard: &Receiver<Heard>) {
    for step in 1..100 {
        let (x, y) = (f64::from(step % 10) / 10.0, f64::from(step / 10) / 10.0);
        distant.move_to(screen, x, y);
        while let Ok(one) = heard.recv_timeout(Duration::from_millis(40)) {
            if matches!(one, Heard::At(..)) {
                return;
            }
        }
    }
    panic!("it is nowhere");
}

#[test]
fn somebody_far_away_writes_and_clicks() {
    let manager = Manager::start("");
    let mut client = manager.connect();
    client.follow_windows();
    let screen = client.screens()[0].id;
    let mut distant = client.lend(&[screen], "us,th", ",").unwrap();
    let window = manager.open("White", "org.a.White");
    until(&mut client, |client| client.windows().iter().any(|it| it.title == "White"));
    hear(&window.heard, |one| one == Heard::Uses);
    distant.key(30, true);
    hear(&window.heard, |one| one == Heard::Key(30, true));
    distant.key(30, false);
    hear(&window.heard, |one| one == Heard::Key(30, false));
    distant.sign(u32::from(b'A'), true).unwrap();
    hear(&window.heard, |one| one == Heard::Holds(1));
    hear(&window.heard, |one| one == Heard::Key(30, true));
    distant.sign(u32::from(b'A'), false).unwrap();
    hear(&window.heard, |one| one == Heard::Holds(0));

    find(&distant, screen, &window.heard);
    distant.move_by(3.0, 2.0);
    hear(&window.heard, |one| matches!(one, Heard::At(..)));
    distant.turn(false, 1);
    hear(&window.heard, |one| one == Heard::Scrolls(15.0));
    distant.button(LEFT, true);
    hear(&window.heard, |one| one == Heard::Button(LEFT, true));
    distant.key(42, true);
    hear(&window.heard, |one| one == Heard::Holds(1));
    // Nothing stays pressed when it ends.
    drop(distant);
    hear(&window.heard, |one| one == Heard::Button(LEFT, false));
    hear(&window.heard, |one| one == Heard::Key(42, false));
}
