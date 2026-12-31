//! With a real bus, and a stand-in on it for logind, which writes into a file as the real one does.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use std::{env, fs, process};

use plumora_bus::Trial;
use plumora_link::{Light, State};
use plumora_screen::{Places, Screen};
use zbus::{connection, fdo};

struct Session(PathBuf);

#[zbus::interface(name = "org.freedesktop.login1.Session")]
impl Session {
    fn set_brightness(&self, kind: &str, name: &str, light: u32) -> fdo::Result<()> {
        assert_eq!(kind, "backlight");
        fs::write(self.0.join(name).join("brightness"), format!("{light}\n")).unwrap();
        Ok(())
    }
}

fn start(places: Places) -> (Screen, Receiver<State>) {
    let (teller, told) = channel();
    let tell = move |state| {
        // The test may be over.
        let _ = teller.send(state);
    };
    (Screen::start(places, tell), told)
}

fn next(told: &Receiver<State>) -> State {
    told.recv_timeout(Duration::from_secs(10)).expect("it is not told")
}

#[test]
fn the_light_changes_for_whoever_sits_there() {
    let folder = env::temp_dir().join(format!("plumora-screen-{}", process::id()));
    let lamp = folder.join("lamp");
    fs::create_dir_all(&lamp).unwrap();
    for (file, text) in [("type", "raw"), ("brightness", "40"), ("max_brightness", "200"), ("actual_brightness", "40")]
    {
        fs::write(lamp.join(file), text).unwrap();
    }
    let bus = Trial::new();
    let (screen, told) = start(Places { lamps: Some(folder.clone()), bus: Some(bus.address.clone()) });
    let light = |now| State::Screen(Some(Light { now, most: 200 }));
    assert_eq!(next(&told), light(40));
    // Nobody is there who could do it, and nothing changes.
    screen.act(90).unwrap();
    assert!(told.recv_timeout(Duration::from_millis(300)).is_err());
    let builder = connection::Builder::address(bus.address.as_str())
        .serve_at("/org/freedesktop/login1/session/auto", Session(folder.clone()))
        .name("org.freedesktop.login1");
    let _logind = zbus::block_on(builder.build()).unwrap();
    screen.act(120).unwrap();
    assert_eq!(next(&told), light(120));
    screen.act(0).unwrap();
    assert_eq!(next(&told), light(2));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn without_a_lamp_there_is_no_light() {
    let (screen, told) = start(Places { lamps: Some("/nowhere".into()), bus: None });
    assert_eq!(next(&told), State::Screen(None));
    screen.act(5).unwrap();
}
