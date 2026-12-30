//! Appointments: from files in a folder of the person, and from addresses that the person has added.

mod dav;
mod fetch;
mod ics;
mod keyring;
mod repeat;
pub mod server;
mod store;

pub use fetch::host;
pub use server::{Outcome, Server, Source};
pub use store::{Agenda, Draft, add, add_address, addresses, change, delete, folder, remove_address, renew};

pub use crate::dates::day_of;
use std::sync::{Arc, Mutex, MutexGuard};

const DAY: i64 = 86_400;

/// Held by whoever reads one of our files and then writes it anew, or takes it away. The person can add something
/// while the calendars of the net are renewed, and one of the two would undo what the other did.
fn hold_files() -> MutexGuard<'static, ()> {
    static FILES: Mutex<()> = Mutex::new(());
    FILES.lock().unwrap_or_else(|error| error.into_inner())
}

/// One time that something takes place, on the clock of this computer: seconds since 1970 as the clock shows
/// them, without a zone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub title: String,
    pub place: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    /// Its name in the file of the person, if it was made here and can be deleted here.
    pub own: Option<String>,
    /// Where it stands on the server, if it came from there.
    pub source: Option<Arc<Source>>,
    /// Whether somebody can change it here: it takes place once, nobody else is invited, and it may be written.
    pub can_change: bool,
}

impl Entry {
    /// Whether some of it is on a day.
    pub fn is_on(&self, day: i64) -> bool {
        // What ends at midnight is not on the next day, but what takes no time is on its own.
        self.start.div_euclid(DAY) <= day && (self.end - 1).max(self.start).div_euclid(DAY) >= day
    }
}
