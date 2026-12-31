//! With a real bus, and programs on it that play.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use plumora_bus::Trial;
use plumora_link::{Music, MusicAct, State};
use plumora_player::Player;
use zbus::object_server::SignalEmitter;
use zbus::{Connection, ObjectPath, Variant, connection};

const PLACE: &str = "/org/mpris/MediaPlayer2";

struct Root(&'static str);

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn identity(&self) -> &str {
        self.0
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> String {
        format!("org.a.{}", self.0)
    }
}

/// Tells what it has to do, and says itself what comes of it.
struct Fake {
    title: String,
    plays: bool,
    at: i64,
    does: Sender<String>,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Fake {
    async fn play_pause(&mut self, #[zbus(signal_emitter)] all: SignalEmitter<'_>) {
        self.plays = !self.plays;
        self.does.send("play".into()).unwrap();
        self.playback_status_changed(&all).await.unwrap();
    }

    fn pause(&self) {
        self.does.send("pause".into()).unwrap();
    }

    async fn next(&mut self, #[zbus(signal_emitter)] all: SignalEmitter<'_>) {
        self.title = "Two".into();
        self.does.send("next".into()).unwrap();
        self.metadata_changed(&all).await.unwrap();
    }

    fn previous(&self) {
        self.does.send("back".into()).unwrap();
    }

    async fn set_position(&mut self, track: ObjectPath<'_>, at: i64, #[zbus(signal_emitter)] all: SignalEmitter<'_>) {
        self.at = at;
        self.does.send(format!("{track} {at}")).unwrap();
        Self::seeked(&all, at).await.unwrap();
    }

    #[zbus(signal)]
    async fn seeked(all: &SignalEmitter<'_>, at: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &str {
        if self.plays { "Playing" } else { "Paused" }
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<&str, Variant<'_>> {
        HashMap::from([
            ("mpris:trackid", Variant::from(ObjectPath::try_from("/track/5").unwrap())),
            ("mpris:length", Variant::new(200_000_000_i64)),
            ("mpris:artUrl", Variant::new("https://example.org/cover.png")),
            ("xesam:title", Variant::new(self.title.as_str())),
        ])
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.at
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }
}

fn play(bus: &Trial, name: &'static str, plays: bool) -> (Connection, Receiver<String>) {
    let (does, heard) = channel();
    let fake = Fake { title: "One".into(), plays, at: 0, does };
    let program = connection::Builder::address(bus.address.as_str())
        .name(format!("org.mpris.MediaPlayer2.{name}"))
        .serve_at(PLACE, Root(name))
        .serve_at(PLACE, fake);
    (zbus::block_on(program.build()).unwrap(), heard)
}

fn start(address: &str) -> (Player, Receiver<State>) {
    let (teller, told) = channel();
    (Player::start(Some(address.to_string()), move |state| teller.send(state).unwrap()), told)
}

fn wait(told: &Receiver<State>, wanted: impl Fn(Option<&Music>) -> bool) -> Option<Music> {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        let State::Music(music) = state else { panic!("{state:?} is of somebody else") };
        if wanted(music.as_ref()) {
            return music;
        }
    }
}

fn is(name: &str, title: &str, plays: bool) -> impl Fn(Option<&Music>) -> bool {
    move |music| music.is_some_and(|it| (it.name.as_str(), it.title.as_str(), it.plays) == (name, title, plays))
}

#[test]
fn the_player_does_what_somebody_wants() {
    let bus = Trial::new();
    let (_program, does) = play(&bus, "Songs", true);
    let (player, told) = start(&bus.address);
    let music = wait(&told, is("Songs", "One", true)).unwrap();
    assert_eq!((music.program.as_str(), music.cover.as_ref()), ("org.a.Songs", None));
    assert!(music.can_play && !music.can_next && music.place.unwrap().can_seek);
    let next = || does.recv_timeout(Duration::from_secs(5)).expect("the program hears nothing");

    player.act(MusicAct::Play).unwrap();
    assert_eq!(next(), "play");
    wait(&told, is("Songs", "One", false));
    player.act(MusicAct::Next).unwrap();
    assert_eq!(next(), "next");
    wait(&told, is("Songs", "Two", false));
    player.act(MusicAct::Seek(70_000)).unwrap();
    assert_eq!(next(), "/track/5 70000000");
    wait(&told, |music| music.is_some_and(|it| it.at(i64::MAX) == 70_000));
    player.act(MusicAct::Back).unwrap();
    player.act(MusicAct::Pause).unwrap();
    assert_eq!([next(), next()], ["back", "pause"]);
}

#[test]
fn players_come_and_go() {
    let bus = Trial::new();
    let (player, told) = start(&bus.address);
    wait(&told, |music| music.is_none());
    assert!(player.act(MusicAct::Play).is_err());
    let (first, _does) = play(&bus, "Songs", true);
    wait(&told, is("Songs", "One", true));
    let (second, _others) = play(&bus, "Films", true);
    wait(&told, is("Films", "One", true));
    // This one only says the same as others.
    let (_echo, _) = play(&bus, "playerctld", true);
    drop(second);
    wait(&told, is("Songs", "One", true));
    drop(first);
    wait(&told, |music| music.is_none());
    assert!(player.act(MusicAct::Next).is_err());
}

#[test]
fn a_bus_that_ends_takes_the_music_along() {
    let bus = Trial::new();
    // Without the number that only this one has.
    let place = bus.address.split(',').next().unwrap().to_string();
    let (_program, _does) = play(&bus, "Songs", true);
    let (_player, told) = start(&place);
    wait(&told, is("Songs", "One", true));
    drop(bus);
    wait(&told, |music| music.is_none());
    let bus = Trial::at(Some(&place));
    let (_program, _does) = play(&bus, "Films", false);
    wait(&told, is("Films", "One", false));
}
