//! What all calendars of the moon need.

use jiff::civil::Date;

/// How many days a month of the moon has.
pub const fn long(is_long: bool) -> i32 {
    if is_long { 30 } else { 29 }
}

/// How many days a date comes after another one.
pub fn days_since(first: Date, date: Date) -> Option<i32> {
    (date >= first).then_some(date.duration_since(first).as_hours() / 24).and_then(|days| i32::try_from(days).ok())
}
