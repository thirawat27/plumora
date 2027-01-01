//! The messages that programs send, such as that somebody has written. Which of them pop up is decided here, and the bar
//! shows them. All that are not closed are kept as long as the daemon runs, and nowhere else. What is in them is private,
//! so nothing of it goes into the log.

mod board;
mod bus;
mod events;
mod keeper;
mod own;
mod pixels;
mod read;
mod ways;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use events::Event;
pub use keeper::Clock;
pub use own::Own;
use own::Owns;
use plumora_link::{NoticeAct, State};
pub use ways::{Way, Ways};

pub struct Notices {
    events: Sender<Event>,
    ways: Arc<Mutex<Ways>>,
    /// Whether there is a bus on which programs could send any.
    is_there: Arc<AtomicBool>,
    owns: Owns,
}

impl Notices {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the session.
    pub fn start(address: Option<String>, clock: Clock, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        let (ways, is_there) = (Arc::<Mutex<Ways>>::default(), Arc::<AtomicBool>::default());
        let owns = Owns::default();
        let shared = (Arc::clone(&ways), Arc::clone(&is_there), owns.clone());
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &shared, (&clock, &tell)));
        Self { events, ways, is_there, owns }
    }

    /// From now on it goes like this.
    pub fn set_ways(&self, ways: Ways) {
        *self.ways.lock().unwrap_or_else(PoisonError::into_inner) = ways;
        let _ = self.events.send(Event::Ways);
    }

    /// Whether others see the screen, or a video of it is made.
    pub fn set_shown(&self, is_shown: bool) {
        let _ = self.events.send(Event::Shown(is_shown));
    }

    /// Hears what somebody does with those of [`ring`](Self::ring): the tag, and the button. Without a button somebody has
    /// closed it.
    pub fn on_answer(&self, hear: impl Fn(String, Option<String>) + Send + 'static) {
        self.owns.on_answer(Box::new(hear));
    }

    /// Shows one of the desktop itself until somebody closes it. One with the same tag goes. As long as there is no bus it
    /// waits, such as in the first moments after the login.
    pub fn ring(&self, own: Own) {
        self.owns.add(own);
        let _ = self.events.send(Event::Ring);
    }

    pub fn take_back(&self, tag: &str) {
        self.owns.forget(tag);
        let _ = self.events.send(Event::TakeBack(tag.into()));
    }

    pub fn act(&self, does: NoticeAct) -> Result<(), String> {
        let is_heard = self.is_there.load(Ordering::Relaxed) && self.events.send(Event::Does(does)).is_ok();
        is_heard.then_some(()).ok_or_else(|| "there is no bus of the session, and so no notices".to_string())
    }
}
