//! Dates and times as the language writes them.

use jiff::civil::{Date, Time, Weekday};

use crate::usual::Hours;
use crate::words::{Words, to_say};

pub(crate) const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub(crate) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The context of names that are cut short: May is as long as its short form, but only in English.
pub(crate) const SHORT: &str = "short";

/// Years are counted since the Buddha in Thai.
const SINCE_BUDDHA: i32 = 543;

impl Words {
    /// `Monday, 28 December 2026`
    pub fn long_date(&self, date: Date) -> String {
        let (weekday, month) = names(date);
        self.date(to_say("{weekday}, {day} {month} {year}"), date, self.say(weekday), self.say(month))
    }

    /// `Mon 28 Dec 2026`
    pub fn short_date(&self, date: Date) -> String {
        let (weekday, month) = names(date);
        let (weekday, month) = (self.say_as(SHORT, &weekday[..3]), self.say_as(SHORT, &month[..3]));
        self.date(to_say("{weekday} {day} {month} {year}"), date, weekday, month)
    }

    /// `Mon 28`, for where there is little room.
    pub fn day(&self, date: Date) -> String {
        let weekday = self.say_as(SHORT, &names(date).0[..3]);
        self.fill("{weekday} {day}", &[("weekday", weekday), ("day", &date.day().to_string())])
    }

    /// `December 2026`
    pub fn month(&self, date: Date) -> String {
        let (weekday, month) = names(date);
        self.date(to_say("{month} {year}"), date, weekday, self.say(month))
    }

    /// `Mon`
    pub fn weekday(&self, weekday: Weekday) -> &str {
        self.say_as(SHORT, &DAYS[usize::from(weekday.to_monday_zero_offset().unsigned_abs())][..3])
    }

    fn date(&self, form: &str, date: Date, weekday: &str, month: &str) -> String {
        let since = if self.language().code() == "th" { SINCE_BUDDHA } else { 0 };
        let (day, year) = (date.day().to_string(), (i32::from(date.year()) + since).to_string());
        self.fill(form, &[("weekday", weekday), ("day", &day), ("month", month), ("year", &year)])
    }

    /// `13:05`, or `1:05 PM`. `Language::hours` knows which one is usual.
    pub fn time(&self, time: Time, hours: Hours, with_seconds: bool) -> String {
        let (hour, minute) = (time.hour(), time.minute());
        let seconds = if with_seconds { format!(":{:02}", time.second()) } else { String::new() };
        if hours == Hours::TwentyFour {
            return format!("{hour:02}:{minute:02}{seconds}");
        }
        // There is no hour 0: midnight and noon are both 12.
        let time = format!("{}:{minute:02}{seconds}", (hour + 11) % 12 + 1);
        let values = [("time", time.as_str())];
        if hour < 12 { self.fill("{time} AM", &values) } else { self.fill("{time} PM", &values) }
    }
}

/// Of the day of the week and the month, in English.
fn names(date: Date) -> (&'static str, &'static str) {
    let place = |number: i8| usize::from(number.unsigned_abs());
    (DAYS[place(date.weekday().to_monday_zero_offset())], MONTHS[place(date.month()) - 1])
}
