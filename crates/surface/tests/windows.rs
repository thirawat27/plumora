//! What the bar knows of windows and workspaces, with the real window manager.

mod support;

use plumora_surface::{Window, Wish};
use support::{Manager, until};

#[test]
fn windows_come_change_and_go() {
    let manager = Manager::start("");
    let first = manager.open("first", "org.first");
    let mut client = manager.connect();
    assert!(client.windows().is_empty(), "nobody has asked for them");
    client.follow_windows();
    until(&mut client, |client| client.windows().len() == 1);
    let _second = manager.open("second", "org.second");
    until(&mut client, |client| client.windows().len() == 2 && client.windows()[1].active);
    let names: Vec<_> = client.windows().iter().map(|it| (it.title.clone(), it.program.clone(), it.space)).collect();
    assert_eq!(names, [("first".into(), "org.first".into(), 1), ("second".into(), "org.second".into(), 1)]);
    let screens = client.screens();
    assert!(client.windows().iter().all(|window| window.screen == screens[0].name && !window.hidden));

    let id = client.windows()[0].id;
    client.wish(id, Wish::Use);
    until(&mut client, |client| client.windows()[0].active && !client.windows()[1].active);
    client.wish(id, Wish::Hide);
    until(&mut client, |client| client.windows()[0].hidden && client.windows()[1].active);
    client.wish(id, Wish::Use);
    until(&mut client, |client| !client.windows()[0].hidden);
    first.rename("another");
    until(&mut client, |client| client.windows()[0].title == "another");
    client.wish(id, Wish::Close);
    until(&mut client, |client| client.windows().len() == 1);
    // It has gone, and the last one must not get what was meant for it.
    client.wish(id, Wish::Close);
    client.wait(Some(std::time::Instant::now() + std::time::Duration::from_millis(100)), &[]).unwrap();
    let left: Vec<Window> = client.windows();
    assert_eq!((left.len(), left[0].title.as_str()), (1, "second"));
}

#[test]
fn workspaces_can_be_seen_and_changed() {
    let manager = Manager::start("workspaces = 3\n");
    let mut client = manager.connect();
    client.follow_windows();
    until(&mut client, |client| client.spaces().len() == 3);
    let screen = client.screens()[0].id;
    let spaces = client.spaces();
    assert!(spaces.iter().zip(1..).all(|(space, number)| space.number == number && space.screen == screen));
    let active = |client: &plumora_surface::Client| {
        client.spaces().iter().filter(|space| space.active).map(|space| space.number).collect::<Vec<_>>()
    };
    until(&mut client, |client| active(client) == [1]);
    client.go_to(spaces[2].id);
    until(&mut client, |client| active(client) == [3]);
    let _window = manager.open("there", "org.there");
    until(&mut client, |client| client.windows().iter().any(|window| window.space == 3));
}
