//! Wi-Fi, cables and VPNs. NetworkManager does the work, and says whenever something changes.

mod keeper;
mod know;
mod plan;
mod work;
mod world;

use std::sync::mpsc::{Sender, channel};
use std::thread;

use keeper::Event;
use plumora_link::{NetworkAct, State};

pub struct Network(Sender<Event>);

impl Network {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the system.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// It begins at once, and what comes of it is told.
    pub fn act(&self, does: NetworkAct) -> Result<(), String> {
        self.0.send(Event::Does(does)).map_err(|_| "the service for the networks is not there".to_string())
    }
}
