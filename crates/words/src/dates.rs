//! Dates and times as the language writes them.

use jiff::ToSpan;
use jiff::civil::{Date, DateTime, Time, Weekday};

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

/// The context of months without a day. A few languages have another form for them, and the others lack these texts.
pub(crate) const ALONE: &str = "alone";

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
        let alone = self.say_as(ALONE, month);
        let month = if alone == month { self.say(month) } else { alone };
        self.date(to_say("{month} {year}"), date, weekday, month)
    }

    /// `Mon`
    pub fn weekday(&self, weekday: Weekday) -> &str {
        self.say_as(SHORT, &DAYS[usize::from(weekday.to_monday_zero_offset().unsigned_abs())][..3])
    }

    /// `Today`, `Tomorrow`, or the short date.
    pub fn near(&self, date: Date, today: Date) -> String {
        if date == today {
            self.say("Today").into()
        } else if today.tomorrow().is_ok_and(|tomorrow| tomorrow == date) {
            self.say("Tomorrow").into()
        } else {
            self.short_date(date)
        }
    }

    /// `09:00 – 10:30`, or `All day`. Something that ends on another day says that too. Whole days end when the next one
    /// begins.
    pub fn span(&self, from: DateTime, until: DateTime, is_whole: bool, hours: Hours) -> String {
        let last = if is_whole { until.checked_sub(1.second()).unwrap_or(until).max(from) } else { until };
        let is_one_day = from.date() == last.date();
        let time = |time: DateTime| self.time(time.time(), hours, false);
        let both = |time: DateTime, told: String| {
            self.fill("{day}, {time}", &[("day", &self.day(time.date())), ("time", &told)])
        };
        let (from, until) = match (is_whole, is_one_day) {
            (true, true) => return self.say("All day").into(),
            (true, false) => (self.day(from.date()), self.day(last.date())),
            (false, true) if from == until => return time(from),
            (false, true) => (time(from), time(until)),
            (false, false) => (both(from, time(from)), both(until, time(until))),
        };
        self.fill("{from} – {until}", &[("from", &from), ("until", &until)])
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

/// The time that somebody has typed: `9:30`, `9.30`, `9`, `9:30 pm`, `๙:๓๐`, or as [`Words::time`] says it in one of our
/// languages.
pub fn read_time(text: &str) -> Option<Time> {
    // Beside numbers that are read from the right there can be signs that nobody sees.
    let is_seen = |sign: &char| !matches!(sign, '\u{200e}' | '\u{200f}' | '\u{2066}'..='\u{2069}');
    let text: String = text.chars().filter(is_seen).map(plain_digit).collect::<String>().trim().to_lowercase();
    // Some languages say it in front of the time: 午後 9:30.
    let begin = text.find(|sign: char| sign.is_ascii_digit())?;
    let (before, text) = (text[..begin].trim(), &text[begin..]);
    let end = text.find(|sign: char| !sign.is_ascii_digit() && !matches!(sign, ':' | '.')).unwrap_or(text.len());
    let (time, after) = (text[..end].trim_end_matches('.'), text[end..].trim());
    let half = match (before, after) {
        (half, "") | ("", half) => half,
        _ => return None,
    };
    let (hour, minute) = time.split_once([':', '.']).unwrap_or((time, "0"));
    let (hour, minute): (i8, i8) = (hour.parse().ok()?, minute.parse().ok()?);
    let is_twelve = (1..=12).contains(&hour);
    let hour = match half {
        "" | "น." | "น" => hour,
        "am" | "a.m." | "a. m." | "ص" | "上午" | "午前" | "오전" | "sa" | "पूर्वाह्न" if is_twelve => {
            hour % 12
        }
        "pm" | "p.m." | "p. m." | "م" | "下午" | "午後" | "오후" | "ch" | "अपराह्न" if is_twelve => {
            hour % 12 + 12
        }
        _ => return None,
    };
    Time::new(hour, minute, 0, 0).ok()
}

fn plain_digit(sign: char) -> char {
    let zero = ['๐', '٠', '۰']
        .into_iter()
        .find(|zero| (*zero..=char::from_u32(*zero as u32 + 9).unwrap_or(*zero)).contains(&sign));
    zero.and_then(|zero| char::from_digit(sign as u32 - zero as u32, 10)).unwrap_or(sign)
}

/// Of the day of the week and the month, in English.
fn names(date: Date) -> (&'static str, &'static str) {
    let place = |number: i8| usize::from(number.unsigned_abs());
    (DAYS[place(date.weekday().to_monday_zero_offset())], MONTHS[place(date.month()) - 1])
}
