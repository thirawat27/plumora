//! How loud the computer is, on what it plays, and with what it hears. PipeWire and PulseAudio both tell this in the
//! language of PulseAudio.

mod keeper;
mod play;
mod read;
mod server;
mod tune;

use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use keeper::Event;
pub use play::{Playing, play_once};
use plumora_link::{SoundAct, State};
pub use tune::{Chime, Tune};

pub struct Sound(Sender<Event>);

impl Sound {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the place of
    /// a socket it is the usual one of the session.
    pub fn start(socket: Option<PathBuf>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || keeper::run(socket.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// It is done as soon as it can be, and what comes of it is told.
    pub fn act(&self, does: SoundAct) -> Result<(), String> {
        self.0.send(Event::Does(does)).map_err(|_| "the service for the sound is not there".to_string())
    }
}
