//! The messages that programs send, such as that somebody has written. Which of them pop up is decided here, and the bar
//! shows them. All that are not closed are kept as long as the daemon runs, and nowhere else. What is in them is private,
//! so nothing of it goes into the log.

mod board;
mod bus;
mod events;
mod keeper;
mod pixels;
mod read;
mod ways;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use events::Event;
use plumora_link::{NoticeAct, State};
pub use ways::{Way, Ways};

/// The hour and the minute that it is now.
pub type Clock = Box<dyn Fn() -> (u8, u8) + Send>;

pub struct Notices {
    events: Sender<Event>,
    ways: Arc<Mutex<Ways>>,
    /// Whether there is a bus on which programs could send any.
    is_there: Arc<AtomicBool>,
}

impl Notices {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the session.
    pub fn start(address: Option<String>, clock: Clock, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        let (ways, is_there) = (Arc::<Mutex<Ways>>::default(), Arc::<AtomicBool>::default());
        let shared = (Arc::clone(&ways), Arc::clone(&is_there));
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &shared, (&clock, &tell)));
        Self { events, ways, is_there }
    }

    /// From now on it goes like this.
    pub fn set_ways(&self, ways: Ways) {
        *self.ways.lock().unwrap_or_else(PoisonError::into_inner) = ways;
        let _ = self.events.send(Event::Ways);
    }

    pub fn act(&self, does: NoticeAct) -> Result<(), String> {
        let is_heard = self.is_there.load(Ordering::Relaxed) && self.events.send(Event::Does(does)).is_ok();
        is_heard.then_some(()).ok_or_else(|| "there is no bus of the session, and so no notices".to_string())
    }
}
