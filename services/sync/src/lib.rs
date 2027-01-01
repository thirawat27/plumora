//! Calendars on a server, such as Nextcloud, iCloud or Fastmail. Each of them is a folder of the calendar here as well, so
//! everything can be read and changed without the internet, and comes together again later. What stands in the events, and
//! who has them, stays out of the log.

mod accounts;
mod address;
mod dav;
mod keys;
mod plan;
mod round;
mod web;
mod xml;

#[cfg(test)]
mod round_tests;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use accounts::Book;
use plumora_link::{AccountAct, Provider, State};

/// How often the servers are asked.
const AGAIN: Duration = Duration::from_secs(15 * 60);
/// Somebody who changes one event often changes another one.
const SOON: Duration = Duration::from_secs(3);

/// Where all is, and how it reaches the rest.
pub struct Ways<T> {
    /// With a folder for each calendar.
    pub folder: PathBuf,
    /// Keeps which accounts there are, and how everything was last.
    pub kept: PathBuf,
    /// Of the bus with the keyring. Without one it is that of the session.
    pub bus: Option<String>,
    pub tell: T,
}

enum Event {
    Does(AccountAct),
    Soon,
}

pub struct Sync(Sender<Event>);

impl Sync {
    /// Goes on as long as the process.
    pub fn start<T: Fn(State) + Send + 'static>(ways: Ways<T>) -> Self {
        let (events, heard) = channel();
        let book = Book::read(ways.folder, ways.kept, ways.bus, Box::new(ways.tell));
        thread::spawn(move || follow(book, &heard));
        Self(events)
    }

    /// It begins at once, and what comes of it is told.
    pub fn act(&self, does: AccountAct) -> Result<(), String> {
        if let AccountAct::Add { address, name, .. } = &does {
            if !address.is_empty() {
                address::Address::typed(address)?;
            } else if matches!(Provider::of(name), None | Some(Provider::Closed(_))) {
                return Err("nobody knows the server of this name".into());
            }
            if name.trim().is_empty() || name.contains(':') {
                return Err("there is no such name".into());
            }
        }
        if let AccountAct::Address { address, .. } = &does {
            address::Address::typed(address)?;
        }
        self.0.send(Event::Does(does)).map_err(|_| "the service for the calendars is not there".to_string())
    }

    /// Something has changed in the calendar, or the network is there again.
    pub fn soon(&self) {
        let _ = self.0.send(Event::Soon);
    }
}

fn follow(mut book: Book, heard: &Receiver<Event>) {
    book.tell();
    let mut due = Instant::now() + SOON;
    loop {
        // Without an account nothing wakes up the computer.
        let event = if book.is_empty() {
            heard.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            heard.recv_timeout(due.saturating_duration_since(Instant::now()))
        };
        match event {
            Ok(Event::Soon) => due = due.min(Instant::now() + SOON),
            Ok(Event::Does(does)) => {
                let is_all = matches!(does, AccountAct::Now);
                book.act(does);
                if is_all {
                    due = Instant::now();
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                book.sync_all();
                due = Instant::now() + AGAIN;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
