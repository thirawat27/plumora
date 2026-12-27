//! Appointments: from files in a folder of the person, and from addresses that the person has added.

mod fetch;
mod ics;
mod repeat;
mod store;

pub use fetch::host;
pub use store::{Agenda, Draft, add, add_address, addresses, delete, folder, remove_address, renew};

use crate::dates;

const DAY: i64 = 86_400;

/// The number of a day since 1970.
pub fn day_of(year: i64, month: u32, day: i64) -> i64 {
    dates::days(year, month, day) - dates::days(1970, 1, 1)
}

/// One time that something takes place, on the clock of this computer: seconds since 1970 as the clock shows
/// them, without a zone.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub place: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
    /// Its name in the file of the person, if it was made here and can be deleted here.
    pub own: Option<String>,
}

impl Entry {
    /// Whether some of it is on a day.
    pub fn is_on(&self, day: i64) -> bool {
        // What ends at midnight is not on the next day, but what takes no time is on its own.
        self.start.div_euclid(DAY) <= day && (self.end - 1).max(self.start).div_euclid(DAY) >= day
    }
}
