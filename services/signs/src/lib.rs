//! What programs show on the bar beside their windows: icons with their menus, and numbers on their buttons.

mod badges;
mod bus;
mod calls;
mod events;
mod keeper;
mod menu;
mod pixels;
mod sign;
mod texts;

use std::sync::mpsc::{Sender, channel};
use std::thread;

use events::Event;
use plumora_link::{SignAct, State};

pub struct Signs(Sender<Event>);

impl Signs {
    /// Goes on as long as the process. `tell` hears how everything is, now and whenever it changes. Without the address
    /// of a bus it is that of the session.
    pub fn start(address: Option<String>, tell: impl Fn(State) + Send + 'static) -> Self {
        let (events, heard) = channel();
        let own = events.clone();
        thread::spawn(move || keeper::run(address.as_deref(), &own, &heard, &tell));
        Self(events)
    }

    /// The program does it as soon as it can, and what comes of it is told.
    pub fn act(&self, sign: u32, does: SignAct) -> Result<(), String> {
        self.0.send(Event::Does(sign, does)).map_err(|_| "the icons of programs are not there".to_string())
    }
}
