//! What the bar knows of windows and workspaces.

use crate::support::{Manager, until};
use plumora_surface::{Window, Wish};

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

#[test]
fn a_window_gives_its_picture_as_small_as_it_is_shown() {
    let manager = Manager::start("");
    let mut client = manager.connect();
    client.follow_windows();
    let _program = manager.open("White", "white");
    until(&mut client, |client| !client.windows().is_empty());
    let window = client.windows()[0].id;
    assert_eq!(client.picture(window), None);
    client.watch(&[(window, (100, 50))]);
    until(&mut client, |client| client.picture(window).is_some());
    let picture = client.picture(window).unwrap();
    assert_eq!(picture.pixels.len(), (picture.size.0 * picture.size.1 * 4) as usize);
    assert!((100..200).contains(&picture.size.0), "{:?}", picture.size);
    let middle = (picture.size.1 / 2 * picture.size.0 + picture.size.0 / 2) as usize * 4;
    assert_eq!(picture.pixels[middle..middle + 4], [255; 4]);
    client.watch(&[]);
    assert_eq!(client.picture(window), None);
    // A window that goes while somebody looks at it does no harm.
    client.watch(&[(window, (100, 50))]);
    client.wish(window, Wish::Close);
    until(&mut client, |client| client.windows().is_empty());
}

#[test]
fn the_window_manager_tells_how_long_its_pictures_take() {
    let manager = Manager::start("");
    let _window = manager.open("first", "org.first");
    let mut client = manager.connect();
    client.follow_windows();
    until(&mut client, |client| client.windows().len() == 1);
    assert!(client.times().is_empty(), "nobody has asked for them");
    client.ask_for_times();
    until(&mut client, |client| !client.times().is_empty());
    let (times, screens) = (client.times(), client.screens());
    assert_eq!((times.len(), times[0].screen.as_str()), (1, screens[0].name.as_str()));
    assert!(times[0].room > 0 && times[0].mean <= times[0].longest, "{times:?}");
}
