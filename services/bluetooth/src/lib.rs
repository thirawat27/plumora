//! Bluetooth. BlueZ does the work, and says whenever something changes.

mod agent;
mod event;
mod keeper;
mod work;
mod world;

use std::sync::mpsc::{Sender, channel};
use std::thread;

use event::Event;
use plumora_link::{BluetoothAct, State};

pub struct Bluetooth(Sender<Event>);

impl Bluetooth {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the system.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// It begins at once, and what comes of it is told.
    pub fn act(&self, does: BluetoothAct) -> Result<(), String> {
        self.0.send(Event::Does(does)).map_err(|_| "the service for Bluetooth is not there".to_string())
    }
}
