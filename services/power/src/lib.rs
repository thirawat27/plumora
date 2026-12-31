//! The batteries, the light below the keys, and what counts more: energy or speed. UPower and the service for the plans
//! know all of this, and say when it changes.

mod battery;
mod keeper;
mod keys;
mod plans;

use std::sync::mpsc::{Sender, channel};
use std::thread;

use keeper::Event;
use plumora_link::{PowerAct, State};

pub struct Power(Sender<Event>);

impl Power {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the system.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// It is done as soon as it can be, and what comes of it is told.
    pub fn act(&self, does: PowerAct) -> Result<(), String> {
        self.0.send(Event::Does(does)).map_err(|_| "the service for the energy is not there".to_string())
    }
}
