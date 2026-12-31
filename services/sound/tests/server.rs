//! With a stand-in for the server, which remembers what it is told.

use std::ffi::{CStr, CString};
use std::io::BufReader;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use plumora_link::{Level, Sound, SoundAct, Source, State};
use pulseaudio::protocol::{
    self, AuthReply, ChannelVolume, Command, Props, PulseError, ServerInfo, SetClientNameReply, SinkInfo,
    SinkInputInfo, SourceInfo, SourceOutputInfo, SubscriptionEvent, SubscriptionEventFacility, SubscriptionEventType,
};

const VERSION: u16 = 35;

#[derive(Default)]
struct World {
    server: ServerInfo,
    outputs: Vec<SinkInfo>,
    inputs: Vec<SourceInfo>,
    players: Vec<SinkInputInfo>,
    listeners: Vec<SourceOutputInfo>,
    hears: Vec<UnixStream>,
}

impl World {
    fn changed(&mut self) {
        let event = Command::SubscribeEvent(SubscriptionEvent {
            event_facility: SubscriptionEventFacility::Sink,
            event_type: SubscriptionEventType::Changed,
            index: Some(0),
        });
        self.hears.retain_mut(|socket| protocol::write_command_message(socket, u32::MAX, &event, VERSION).is_ok());
    }
}

struct Trial {
    place: PathBuf,
    world: Arc<Mutex<World>>,
}

impl Trial {
    fn new(name: &str) -> Self {
        let place = env::temp_dir().join(format!("plumora-sound-{}-{name}", process::id()));
        let output = |index, name: &CStr, description: &CStr| SinkInfo {
            index,
            name: name.into(),
            description: Some(description.into()),
            cvolume: ChannelVolume::norm(2),
            ..SinkInfo::new_dummy(index)
        };
        let input = |index, name: &CStr, of: Option<u32>| SourceInfo {
            index,
            name: name.into(),
            cvolume: ChannelVolume::norm(1),
            monitor_of_sink_index: of,
            ..SourceInfo::default()
        };
        let named = |program: &CStr, role: &CStr| {
            let mut props = Props::new();
            props.set(protocol::Prop::ApplicationName, program);
            props.set(protocol::Prop::ApplicationProcessBinary, c"firefox");
            props.set(protocol::Prop::MediaRole, role);
            props
        };
        let player = |index, role: &CStr| SinkInputInfo {
            index,
            name: c"A song".into(),
            cvolume: ChannelVolume::norm(2),
            props: named(c"Firefox", role),
            has_volume: true,
            volume_writable: true,
            ..SinkInputInfo::default()
        };
        let listener = |index, source_index, way: Option<&CStr>| SourceOutputInfo {
            index,
            source_index,
            cvolume: ChannelVolume::norm(1),
            props: named(if way.is_some() { c"Mixer" } else { c"Calls" }, c"phone"),
            resample_method: way.map(CString::from),
            ..SourceOutputInfo::default()
        };
        let world = World {
            server: ServerInfo {
                default_sink_name: Some(c"speaker".into()),
                default_source_name: Some(c"microphone".into()),
                ..ServerInfo::default()
            },
            outputs: vec![output(0, c"speaker", c"Speaker\n"), output(1, c"screen", c"Screen")],
            inputs: vec![input(0, c"speaker.monitor", Some(0)), input(1, c"microphone", None)],
            players: vec![player(7, c"music"), player(8, c"event")],
            // One listens to what is played, and one only shows how loud it is.
            listeners: vec![listener(1, 1, None), listener(2, 0, None), listener(3, 1, Some(c"peaks"))],
            hears: Vec::new(),
        };
        let trial = Self { place, world: Arc::new(Mutex::new(world)) };
        trial.open();
        trial
    }

    fn open(&self) {
        let _ = fs::remove_file(&self.place);
        let listener = UnixListener::bind(&self.place).unwrap();
        let world = Arc::clone(&self.world);
        thread::spawn(move || {
            for socket in listener.incoming() {
                let (socket, world) = (socket.unwrap(), Arc::clone(&world));
                thread::spawn(move || answer(socket, &world));
            }
        });
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.place);
    }
}

/// Until the other side goes.
fn answer(socket: UnixStream, world: &Mutex<World>) {
    let mut heard = BufReader::new(socket.try_clone().unwrap());
    let mut to = socket;
    while let Ok((number, command)) = protocol::read_command_message(&mut heard, VERSION) {
        let mut world = world.lock().unwrap();
        macro_rules! reply {
            ($what:expr) => {
                protocol::write_reply_message(&mut to, number, $what, VERSION).unwrap()
            };
        }
        match command {
            // Without a cookie of the right length PulseAudio ends the talk.
            Command::Auth(greeting) if greeting.cookie.len() != 256 => return,
            Command::Auth(_) => reply!(&AuthReply { version: VERSION, use_memfd: false, use_shm: false }),
            Command::SetClientName(_) => reply!(&SetClientNameReply { client_id: 1 }),
            Command::GetServerInfo => reply!(&world.server),
            Command::GetSinkInfoList => reply!(&world.outputs),
            Command::GetSourceInfoList => reply!(&world.inputs),
            Command::GetSinkInputInfoList => reply!(&world.players),
            Command::GetSourceOutputInfoList => reply!(&world.listeners),
            Command::Subscribe(_) => {
                protocol::write_ack_message(&mut to, number).unwrap();
                world.hears.push(to.try_clone().unwrap());
            }
            Command::SetDefaultSink(name) if world.outputs.iter().all(|output| output.name != name) => {
                protocol::write_error(&mut to, number, &PulseError::NoEntity).unwrap();
            }
            other => {
                match other {
                    Command::SetDefaultSink(name) => world.server.default_sink_name = Some(name),
                    Command::SetSinkVolume(it) => world.outputs[0].cvolume = it.volume,
                    Command::SetSourceMute(it) => world.inputs[1].muted = it.mute,
                    Command::SetSinkInputVolume(it) => {
                        world.players.iter_mut().find(|player| player.index == it.index).unwrap().cvolume = it.volume;
                    }
                    other => panic!("{other:?}"),
                }
                protocol::write_ack_message(&mut to, number).unwrap();
                world.changed();
            }
        }
    }
}

fn start(trial: &Trial) -> (plumora_sound::Sound, Receiver<State>) {
    let (teller, told) = channel();
    let tell = move |state| {
        // The test may be over.
        let _ = teller.send(state);
    };
    (plumora_sound::Sound::start(Some(trial.place.clone()), tell), told)
}

fn wait(told: &Receiver<State>, wanted: impl Fn(&Sound) -> bool) -> Sound {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let state = told.recv_timeout(until.saturating_duration_since(Instant::now())).expect("it is not told");
        if let State::Sound(sound) = state
            && wanted(&sound)
        {
            return sound;
        }
    }
}

#[test]
fn everything_is_told_and_can_be_changed() {
    let trial = Trial::new("all");
    let (service, told) = start(&trial);
    let sound = wait(&told, |sound| !sound.outputs.is_empty());
    let names: Vec<_> = sound.outputs.iter().map(|it| (it.id.as_str(), it.name.as_str(), it.is_chosen)).collect();
    assert_eq!(names, [("speaker", "Speaker", true), ("screen", "Screen", false)]);
    assert_eq!(sound.outputs[0].level, Level { loud: 100, is_silent: false });
    // Without a name for people it has the other one. What an output plays is no microphone.
    let names: Vec<_> = sound.inputs.iter().map(|it| (it.name.as_str(), it.is_chosen)).collect();
    assert_eq!(names, [("microphone", true)]);
    let players: Vec<_> = sound.players.iter().map(|it| (it.number, it.program.as_str(), it.name.as_str())).collect();
    assert_eq!(players, [(7, "firefox", "Firefox")]);
    assert_eq!(sound.players[0].title, "A song");
    assert_eq!(sound.listeners, ["Calls"]);

    let act = |does| service.act(does).unwrap();
    act(SoundAct::Loud(Source::Output("speaker".into()), 40));
    wait(&told, |sound| sound.outputs[0].level.loud == 40);
    act(SoundAct::Loud(Source::Player(7), 130));
    wait(&told, |sound| sound.players[0].level.loud == 130);
    act(SoundAct::Silent(Source::Input("microphone".into()), true));
    wait(&told, |sound| sound.inputs[0].level.is_silent);
    act(SoundAct::Hear(None));
    wait(&told, |sound| !sound.is_deaf());
    act(SoundAct::Hear(None));
    wait(&told, Sound::is_deaf);
    act(SoundAct::Hear(Some(true)));
    wait(&told, |sound| !sound.is_deaf());
    // One that has gone meanwhile does no harm.
    act(SoundAct::Choose(Source::Output("gone".into())));
    act(SoundAct::Loud(Source::Player(99), 10));
    act(SoundAct::Choose(Source::Output("screen".into())));
    wait(&told, |sound| sound.outputs[1].is_chosen && !sound.outputs[0].is_chosen);
}

#[test]
fn a_computer_without_sound_has_none() {
    let trial = Trial::new("none");
    {
        let mut world = trial.world.lock().unwrap();
        world.outputs.truncate(1);
        world.outputs[0].name = c"auto_null".into();
        world.inputs.clear();
        world.players.clear();
        world.listeners.clear();
    }
    let (_service, told) = start(&trial);
    // Once before it asks, and once with the answer.
    for _ in 0..2 {
        assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(State::Sound(Sound::default())));
    }
}

#[test]
fn a_server_can_end_and_come_again() {
    let trial = Trial::new("again");
    let (_service, told) = start(&trial);
    wait(&told, |sound| !sound.outputs.is_empty());
    for socket in trial.world.lock().unwrap().hears.drain(..) {
        socket.shutdown(std::net::Shutdown::Both).unwrap();
    }
    wait(&told, |sound| sound.outputs.is_empty());
    wait(&told, |sound| !sound.outputs.is_empty());
}
