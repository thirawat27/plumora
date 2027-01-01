//! Runs the daemon in a folder of its own.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use jiff::civil::date;
use plumora_link::{Act, Ask, CalendarAct, Draft, Follower, Frame, Repeat, State, Talk, Topic, VERSION, line};

struct Daemon {
    folder: PathBuf,
    child: Child,
}

impl Daemon {
    fn start(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-daemon-{}-{name}", std::process::id()));
        fs::create_dir_all(folder.join("config")).unwrap();
        let child = Self::run(&folder);
        let daemon = Self { folder, child };
        daemon.wait();
        daemon
    }

    fn run(folder: &PathBuf) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_plumora-daemon"));
        command.env("XDG_RUNTIME_DIR", folder).env("XDG_CONFIG_HOME", folder.join("config"));
        command.env("XDG_DATA_HOME", folder.join("data")).env("XDG_STATE_HOME", folder.join("state"));
        command.env("WAYLAND_DISPLAY", "wayland-5").stderr(Stdio::null()).spawn().unwrap()
    }

    fn wait(&self) {
        until(|| Talk::begin(&self.socket()).is_ok());
    }

    fn socket(&self) -> PathBuf {
        self.folder.join("plumora/wayland-5")
    }

    fn file(&self) -> PathBuf {
        self.folder.join("config/plumora/settings.toml")
    }

    fn crash(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn until(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "it takes too long");
        sleep(Duration::from_millis(5));
    }
}

fn dark(is: bool) -> State {
    State::Settings(format!("[look]\ndark = {is}\n"))
}

fn set_dark(word: &str) -> Act {
    Act::Set { name: "look.dark".into(), word: word.into() }
}

#[test]
fn a_change_reaches_the_file_and_everybody() {
    let daemon = Daemon::start("change");
    let mut other = Talk::begin(&daemon.socket()).unwrap();
    other.follow(&[Topic::Settings]).unwrap();
    assert_eq!(other.state().unwrap(), State::Settings(String::new()));
    let mut talk = Talk::begin(&daemon.socket()).unwrap();
    talk.act(set_dark("on")).unwrap();
    assert_eq!(fs::read_to_string(daemon.file()).unwrap(), "[look]\ndark = true\n");
    assert_eq!(other.state().unwrap(), dark(true));
    let why = talk.act(set_dark("blue")).unwrap_err().to_string();
    assert_eq!(why, "look.dark has to be true or false");
    talk.act(Act::Forget { name: "look.dark".into() }).unwrap();
    assert_eq!(other.state().unwrap(), State::Settings(String::new()));
}

#[test]
fn what_nobody_keeps_goes_back() {
    let daemon = Daemon::start("try");
    let mut other = Talk::begin(&daemon.socket()).unwrap();
    other.follow(&[Topic::Settings]).unwrap();
    assert_eq!(other.state().unwrap(), State::Settings(String::new()));
    let mut talk = Talk::begin(&daemon.socket()).unwrap();
    let mut try_out = |word: &str, seconds| talk.act(Act::Try { name: "look.dark".into(), word: word.into(), seconds });
    try_out("on", 60).unwrap();
    assert_eq!(other.state().unwrap(), dark(true));
    // Back to what was before both.
    try_out("off", 1).unwrap();
    assert_eq!(other.state().unwrap(), dark(false));
    assert_eq!(other.state().unwrap(), State::Settings(String::new()));
    assert!(try_out("blue", 1).is_err());
    try_out("on", 1).unwrap();
    assert_eq!(other.state().unwrap(), dark(true));
    talk.act(Act::Keep).unwrap();
    assert!(talk.act(Act::Keep).is_err());
    assert_eq!(other.state_until(Instant::now() + Duration::from_millis(1500)).unwrap(), None);
}

#[test]
fn a_file_that_somebody_writes_counts_at_once() {
    let daemon = Daemon::start("file");
    let mut talk = Talk::begin(&daemon.socket()).unwrap();
    talk.follow(&[Topic::Settings]).unwrap();
    talk.state().unwrap();
    until(|| daemon.file().parent().unwrap().is_dir());
    fs::write(daemon.file(), "[look]\ndark = true\n").unwrap();
    assert_eq!(talk.state().unwrap(), dark(true));
    // As most editors do it.
    let new = daemon.file().with_extension("new");
    fs::write(&new, "[look]\ndark = false\n").unwrap();
    fs::rename(new, daemon.file()).unwrap();
    assert_eq!(talk.state().unwrap(), dark(false));
}

#[test]
fn pictures_are_measured_only_while_somebody_wants_to_know() {
    let daemon = Daemon::start("trace");
    let mut bar = Talk::begin(&daemon.socket()).unwrap();
    bar.follow(&[Topic::Traced]).unwrap();
    assert_eq!(bar.state().unwrap(), State::Traced(false));
    let mut tracer = Talk::begin(&daemon.socket()).unwrap();
    tracer.follow(&[Topic::Frames]).unwrap();
    assert_eq!(bar.state().unwrap(), State::Traced(true));
    let frame = Frame { program: "bar".into(), drawn: 7, ..Frame::default() };
    let mut other = Talk::begin(&daemon.socket()).unwrap();
    // The same one twice is two pictures.
    (0..2).for_each(|_| other.act(Act::Frame(frame.clone())).unwrap());
    let end = Instant::now() + Duration::from_secs(5);
    (0..2).for_each(|_| assert_eq!(tracer.state_until(end).unwrap(), Some(State::Frame(frame.clone()))));
    assert_eq!(tracer.state_until(Instant::now() + Duration::from_millis(30)).unwrap(), None);
    drop(tracer);
    assert_eq!(bar.state().unwrap(), State::Traced(false));
}

#[test]
fn the_bar_and_the_menu_know_where_the_menu_is_open() {
    let daemon = Daemon::start("menu");
    let (mut menu, mut bar) = (Talk::begin(&daemon.socket()).unwrap(), Talk::begin(&daemon.socket()).unwrap());
    menu.follow(&[Topic::Menu]).unwrap();
    for screen in [Some("DP-1".to_string()), None] {
        bar.act(Act::Menu(screen.clone())).unwrap();
        assert_eq!(menu.state().unwrap(), State::Menu(screen));
    }
}

#[test]
fn the_command_for_the_panel_reaches_the_bar() {
    let daemon = Daemon::start("panel");
    let (mut command, mut bar) = (Talk::begin(&daemon.socket()).unwrap(), Talk::begin(&daemon.socket()).unwrap());
    assert!(command.act(Act::Panel).is_err());
    assert!(command.act(Act::Reopen).is_err());
    assert!(command.act(Act::Overview).is_err());
    assert!(command.act(Act::Shelf).is_err());
    bar.follow(&[Topic::Panel, Topic::Menu]).unwrap();
    // When it hears this, it is in the list.
    command.act(Act::Menu(None)).unwrap();
    assert_eq!(bar.state().unwrap(), State::Menu(None));
    command.act(Act::Panel).unwrap();
    assert_eq!(bar.state().unwrap(), State::Panel);
}

#[test]
fn who_follows_finds_the_next_daemon() {
    let mut daemon = Daemon::start("crash");
    let mut follower = Follower::new(daemon.socket(), &[Topic::Settings]);
    let mut heard = Vec::new();
    until(|| {
        heard.extend(follower.take());
        !heard.is_empty()
    });
    assert!(follower.act(set_dark("on")));
    until(|| follower.take() == [dark(true)]);
    daemon.crash();
    until(|| follower.take().is_empty() && follower.file().is_none());
    assert!(!follower.act(set_dark("off")));
    daemon.child = Daemon::run(&daemon.folder);
    let begin = Instant::now();
    until(|| follower.take() == [dark(true)]);
    assert!(begin.elapsed() < Duration::from_secs(2), "{:?}", begin.elapsed());
}

#[test]
fn who_follows_can_want_to_know_more_and_less() {
    let daemon = Daemon::start("more");
    let mut follower = Follower::new(daemon.socket(), &[Topic::Settings]);
    until(|| !follower.take().is_empty());
    let all = [Topic::Settings, Topic::Menu];
    follower.follow(&all);
    assert!(follower.act(Act::Menu(None)));
    until(|| follower.take() == [State::Menu(None)]);
    follower.follow(&[Topic::Settings]);
    assert!(follower.act(Act::Menu(Some("DP-1".into()))));
    follower.follow(&all);
    until(|| follower.take() == [State::Menu(Some("DP-1".into()))]);
}

#[test]
fn a_second_daemon_does_not_take_the_place_of_the_first() {
    let daemon = Daemon::start("second");
    let mut second = Daemon::run(&daemon.folder);
    assert!(!second.wait().unwrap().success());
    Talk::begin(&daemon.socket()).unwrap().act(set_dark("on")).unwrap();
}

#[test]
fn who_talks_nonsense_disturbs_nobody() {
    let daemon = Daemon::start("nonsense");
    let mut rude = UnixStream::connect(daemon.socket()).unwrap();
    rude.write_all(b"GET / HTTP/1.1\n\n").unwrap();
    assert_eq!(rude.read(&mut [0; 64]).unwrap(), 0);
    let mut old = UnixStream::connect(daemon.socket()).unwrap();
    old.write_all(line(&Ask::Hello(0)).as_bytes()).unwrap();
    let mut heard = String::new();
    old.read_to_string(&mut heard).unwrap();
    assert_eq!(heard, format!("{{\"hello\":{VERSION}}}\n"));
    Talk::begin(&daemon.socket()).unwrap().act(set_dark("on")).unwrap();
}

#[test]
fn it_ends_with_the_session() {
    let daemon = Daemon::start("session");
    let folder = daemon.folder.join("other");
    fs::create_dir_all(&folder).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_plumora-daemon"));
    command.arg("--with-input").env("XDG_RUNTIME_DIR", &folder).env("XDG_CONFIG_HOME", &folder);
    let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
    let input = child.stdin.take();
    until(|| Talk::begin(&folder.join("plumora/wayland-0")).is_ok() || folder.join("plumora").is_dir());
    assert!(child.try_wait().unwrap().is_none());
    drop(input);
    until(|| child.try_wait().unwrap().is_some_and(|ended| ended.success()));
}

#[test]
fn an_event_is_kept_as_a_file_and_told_to_everybody() {
    let daemon = Daemon::start("calendar");
    let (mut asks, mut hears) = (Talk::begin(&daemon.socket()).unwrap(), Talk::begin(&daemon.socket()).unwrap());
    hears.follow(&[Topic::Coming, Topic::Days]).unwrap();
    let from = date(2090, 1, 2).at(9, 0, 0, 0);
    let is = Draft {
        title: "งาน".into(),
        from,
        until: date(2090, 1, 2).at(10, 0, 0, 0),
        is_whole: false,
        repeats: Repeat::Weekly,
        reminder: None,
    };
    let look = CalendarAct::Look { from: date(2090, 1, 1), until: date(2090, 2, 1) };
    asks.act(Act::Calendar(look)).unwrap();
    asks.act(Act::Calendar(CalendarAct::Add(is.clone()))).unwrap();
    let days = loop {
        match hears.state_until(Instant::now() + Duration::from_secs(10)).unwrap() {
            Some(State::Days(days)) if !days.all.is_empty() => break days,
            Some(_) => {}
            None => panic!("nobody hears of the event"),
        }
    };
    assert_eq!((days.all.len(), &days.all[0].is, days.trouble.as_str()), (5, &is, ""));
    let folder = daemon.folder.join("data/plumora/calendars/personal");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    let event = days.all[0].event.clone();
    asks.act(Act::Calendar(CalendarAct::Delete { event: event.clone(), only: None })).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    assert!(asks.act(Act::Calendar(CalendarAct::Delete { event, only: None })).is_err());
    asks.act(Act::Calendar(CalendarAct::Back)).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}
