//! Plays a tune again and again until somebody has heard it, or something short once.

use std::ffi::CStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use pulseaudio::protocol::stream::BufferAttr;
use pulseaudio::protocol::{
    ChannelMap, ChannelVolume, Command, CreatePlaybackStreamReply, DEFAULT_SINK, PlaybackStreamParams, Prop, Props,
    ProtocolError, SampleFormat, SampleSpec,
};

use crate::server::{Result, Server};
use crate::tune::{Chime, RATE, Tune, loud};

/// So much is sent before it is heard. More would still be heard after the end.
const AHEAD: u32 = RATE / 4 * 2;

/// It plays until this goes, or for as long as was said.
pub struct Playing(Arc<AtomicBool>);

impl Playing {
    /// Without the place of a socket it is the usual one of the session. Where there is no server, that is said, and
    /// nothing is heard.
    pub fn start(socket: Option<PathBuf>, tune: Tune, long: Duration) -> Self {
        let is_over = Arc::<AtomicBool>::default();
        let shared = Arc::clone(&is_over);
        thread::spawn(move || {
            let until = Instant::now() + long;
            let is_over = || shared.load(Ordering::Relaxed) || Instant::now() >= until;
            let round = tune.round();
            let sample = |at: u64| round[(at % round.len() as u64) as usize] * loud(at) * 0.8;
            let done = Server::reach(socket.as_deref()).and_then(|server| play(server, ALARM, &sample, &is_over));
            if let Err(error) = done {
                complain!("plumora-daemon: an alarm rings, and nobody can hear it: {error}");
            }
        });
        Self(is_over)
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// What it is called in lists of all that plays, and what it is for.
type Name = (&'static CStr, &'static CStr);

const ALARM: Name = (c"Alarm", c"alarm");
const EVENT: Name = (c"Plumora", c"event");
/// After the last sample, until it has come out of the speakers.
const REST: Duration = Duration::from_millis(400);

/// Comes back when it is over. It is softer than music.
pub fn play_once(socket: Option<&Path>, chime: Chime) -> std::result::Result<(), String> {
    let samples = chime.samples();
    let until = Instant::now() + Duration::from_secs_f32(samples.len() as f32 / RATE as f32) + REST;
    let sample = |at: u64| samples.get(at as usize).copied().unwrap_or_default() * 0.4;
    Server::reach(socket)
        .and_then(|server| play(server, EVENT, &sample, &|| Instant::now() >= until))
        .map_err(|error| error.to_string())
}

fn play(mut server: Server, name: Name, sample: &dyn Fn(u64) -> f32, is_over: &dyn Fn() -> bool) -> Result<()> {
    let mut props = Props::new();
    props.set(Prop::MediaName, name.0);
    // Servers know by this that calls and music have to wait, if they do that.
    props.set(Prop::MediaRole, name.1);
    let stream: CreatePlaybackStreamReply = server.ask(&Command::CreatePlaybackStream(PlaybackStreamParams {
        sample_spec: SampleSpec { format: SampleFormat::S16Le, channels: 1, sample_rate: RATE },
        channel_map: ChannelMap::mono(),
        cvolume: Some(ChannelVolume::norm(1)),
        sink_name: Some(DEFAULT_SINK.to_owned()),
        buffer_attr: BufferAttr { target_length: AHEAD, ..BufferAttr::default() },
        props,
        ..PlaybackStreamParams::default()
    }))?;
    let mut sent = 0_u64;
    let mut send = |server: &mut Server, bytes: u32| {
        let count = u64::from(bytes / 2);
        let sample = |at: u64| ((sample(at) * f32::from(i16::MAX)) as i16).to_le_bytes();
        let all: Vec<u8> = (sent..sent + count).flat_map(sample).collect();
        sent += count;
        server.give(stream.channel, &all)
    };
    send(&mut server, stream.requested_bytes)?;
    while !is_over() {
        match server.hear() {
            Ok(Command::Request(request)) if request.channel == stream.channel => send(&mut server, request.length)?,
            Ok(Command::PlaybackStreamKilled(_)) => return Ok(()),
            Ok(Command::Error(error)) => return Err(ProtocolError::ServerError(error)),
            // Such as that it has begun.
            Ok(_) => {}
            // Nobody hears it for now, such as while the output sleeps.
            Err(ProtocolError::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(error) => return Err(error),
        }
    }
    // The stream goes with the connection, and so what is not heard yet.
    Ok(())
}
