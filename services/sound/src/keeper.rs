//! Asks for everything again whenever something has changed, and does what somebody wants.

use std::ffi::CString;
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use plumora_base::complain;
use plumora_link::{Sound, SoundAct, Source, State};
use pulseaudio::protocol::{
    Command, ProtocolError, SetDeviceMuteParams, SetDeviceVolumeParams, SetStreamMuteParams, SetStreamVolumeParams,
};

use crate::read::{All, louder};
use crate::server::{Result, Server};

/// One change comes as several events, and more come while somebody moves a slider.
const TOGETHER: Duration = Duration::from_millis(30);

pub enum Event {
    Changed,
    /// The server has ended.
    Ended,
    Does(SoundAct),
}

pub fn run(place: Option<&Path>, events: &Sender<Event>, heard: &Receiver<Event>, tell: &dyn Fn(State)) {
    plumora_base::always("the sound", heard, || {
        tell(State::Sound(Sound::default()));
        let mut server = Server::reach(place)?;
        let (listener, events) = (Server::reach(place)?, events.clone());
        thread::spawn(move || {
            // Why it ended is said when the next one is looked for.
            let _ = listener.listen(|| events.send(Event::Changed).is_ok());
            let _ = events.send(Event::Ended);
        });
        follow(&mut server, heard, tell)
    });
}

/// Until the server ends.
fn follow(server: &mut Server, heard: &Receiver<Event>, tell: &dyn Fn(State)) -> Result<()> {
    let mut all = All::default();
    let mut due: Option<Instant> = None;
    loop {
        let event = match due {
            Some(due) => heard.recv_timeout(due.saturating_duration_since(Instant::now())),
            None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match event {
            Ok(Event::Ended) | Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(Event::Changed) => {
                due.get_or_insert_with(|| Instant::now() + TOGETHER);
            }
            Ok(Event::Does(does)) => match act(server, &all, &does) {
                // It has gone, or this is not possible with it.
                Err(ProtocolError::ServerError(why)) => {
                    complain!("plumora-daemon: {does:?} is not possible: {why:?}");
                }
                done => done?,
            },
            Err(RecvTimeoutError::Timeout) => {
                due = None;
                all = All::ask(server)?;
                tell(State::Sound(all.told()));
            }
        }
    }
}

fn act(server: &mut Server, all: &All, does: &SoundAct) -> Result<()> {
    if let SoundAct::Hear(wanted) = does {
        let sound = all.told();
        let hears = wanted.unwrap_or_else(|| sound.is_deaf());
        for input in sound.inputs {
            act(server, all, &SoundAct::Silent(Source::Input(input.id), !hears))?;
        }
        return Ok(());
    }
    let text = |id: &str| CString::new(id).map_err(|error| ProtocolError::Invalid(error.to_string()));
    let command = match does {
        SoundAct::Choose(Source::Output(id)) => Command::SetDefaultSink(text(id)?),
        SoundAct::Choose(Source::Input(id)) => Command::SetDefaultSource(text(id)?),
        SoundAct::Choose(Source::Player(_)) | SoundAct::Hear(_) => return Ok(()),
        SoundAct::Loud(source, loud) => {
            let Some(before) = all.levels(source) else { return Ok(()) };
            let volume = louder(before, *loud);
            let device = |id: &str| -> Result<_> {
                Ok(SetDeviceVolumeParams { device_index: None, device_name: Some(text(id)?), volume })
            };
            match source {
                Source::Output(id) => Command::SetSinkVolume(device(id)?),
                Source::Input(id) => Command::SetSourceVolume(device(id)?),
                Source::Player(index) => Command::SetSinkInputVolume(SetStreamVolumeParams { index: *index, volume }),
            }
        }
        SoundAct::Silent(source, mute) => {
            let device = |id: &str| -> Result<_> {
                Ok(SetDeviceMuteParams { device_index: None, device_name: Some(text(id)?), mute: *mute })
            };
            match source {
                Source::Output(id) => Command::SetSinkMute(device(id)?),
                Source::Input(id) => Command::SetSourceMute(device(id)?),
                Source::Player(index) => Command::SetSinkInputMute(SetStreamMuteParams { index: *index, mute: *mute }),
            }
        }
    };
    server.act(&command)
}
