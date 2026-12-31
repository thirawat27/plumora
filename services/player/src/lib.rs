//! The programs that play music or films, as all of them tell it on the bus of the session (MPRIS). Only one of them
//! counts: the one that plays, or else that has played last. What somebody hears is private, so nothing of it goes into
//! the log, and no picture is fetched from elsewhere.

mod choice;
mod keeper;
mod read;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;

use keeper::Event;
use plumora_link::{MusicAct, State};

pub struct Player {
    events: Sender<Event>,
    /// Whether there is a program that plays.
    is_there: Arc<AtomicBool>,
}

impl Player {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the session.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let (own, is_there) = (events.clone(), Arc::<AtomicBool>::default());
        let shared = Arc::clone(&is_there);
        let tell = move |music: Option<_>| {
            shared.store(music.is_some(), Ordering::Relaxed);
            tell(State::Music(music));
        };
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &tell));
        Self { events, is_there }
    }

    /// It is done as soon as it can be, and what comes of it is told.
    pub fn act(&self, does: MusicAct) -> Result<(), String> {
        let is_heard = self.is_there.load(Ordering::Relaxed) && self.events.send(Event::Does(does)).is_ok();
        is_heard.then_some(()).ok_or_else(|| "no program plays anything".to_string())
    }
}
