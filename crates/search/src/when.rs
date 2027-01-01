//! Puts a day and a time together, and says what else stood there.

use jiff::civil::{DateTime, Time};
use jiff::{ToSpan, civil};

use crate::clock::{Clock, Half, clock};
use crate::day::{Day, Part, day, days, is_unclear};
use crate::scan::{Scan, find, plain};

/// Nobody plans anything with more letters.
const LONGEST: usize = 300;
/// They say nothing at the edge of a name.
const SMALL: [&str; 19] = [
    "at",
    "on",
    "by",
    "for",
    "from",
    "me",
    "please",
    "ตอน",
    "เวลา",
    "วัน",
    "ใน",
    "นะ",
    "ครับ",
    "ค่ะ",
    "คะ",
    "ด้วย",
    "หน่อย",
    "ให้หน่อย",
    "ที",
];
/// Another day than all that can be read here, or more than one.
const OTHER: [&str; 20] = [
    "every",
    "each",
    "daily",
    "weekly",
    "yesterday",
    "weekdays",
    "next week",
    "next month",
    "next year",
    "ทุกวัน",
    "ทุกสัปดาห์",
    "ทุกอาทิตย์",
    "ทุกเดือน",
    "ทุกปี",
    "ทุกเช้า",
    "ทุกเย็น",
    "เมื่อวาน",
    "สัปดาห์หน้า",
    "อาทิตย์หน้า",
    "เดือนหน้า",
];

/// An event in the night is rare, and an alarm is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Use {
    Event,
    Alarm,
}

#[derive(Debug, PartialEq)]
pub(crate) struct When {
    pub at: DateTime,
    /// Whether somebody has said the day.
    pub has_day: bool,
    /// What it is about.
    pub rest: String,
}

/// Nothing without a time that is meant as one.
pub(crate) fn when(text: &str, now: DateTime, what: Use) -> Option<When> {
    if text.len() > LONGEST * 4 || is_repeated(text) {
        return None;
    }
    let text = text.replace("\u{e4d}\u{e32}", "\u{e33}");
    let (place, clock) = clock(&plain(&text))?;
    let text = cut(&text, place);
    let signs = plain(&text);
    // From one time to another is more than can be said here.
    if crate::clock::clock(&signs).is_some() {
        return None;
    }
    let found = day(&signs);
    if found.is_none() && (is_unclear(&signs) || clock.is_weak && what == Use::Event) {
        return None;
    }
    let (place, day, part) = match found {
        Some((place, day, part)) => (place, Some(day), part),
        None => (0..0, None, None),
    };
    let rest = cut(&text, place);
    let time = hour_of(clock, part, what)?;
    let today = now.date();
    let at = match day {
        Some(Day::In(0)) if part == Some(Part::Night) && time.hour() < 5 => {
            // The night of today ends tomorrow.
            let first = today.to_datetime(time);
            if now.hour() < 5 && first > now { first } else { first.checked_add(1.day()).ok()? }
        }
        Some(day) => {
            let ahead = days(day, today).map(|date| date.to_datetime(time)).find(|at| *at > now);
            match ahead {
                Some(at) => at,
                // It was said to be today, and an alarm cannot ring any more then.
                None if what == Use::Event => days(day, today).next()?.to_datetime(time),
                None if day == Day::In(0) => today.to_datetime(time).checked_add(1.day()).ok()?,
                None => return None,
            }
        }
        None => {
            let first = today.to_datetime(time);
            if first > now { first } else { first.checked_add(1.day()).ok()? }
        }
    };
    Some(When { at, has_day: day.is_some(), rest: tidy(&rest) })
}

fn hour_of(clock: Clock, part: Option<Part>, what: Use) -> Option<Time> {
    let Clock { mut hour, minute, half, .. } = clock;
    let is_later = match (half, part) {
        (Half::Sure, _) | (_, Some(Part::Morning)) => false,
        (Half::Open, Some(Part::Later | Part::Night)) => true,
        // `พรุ่งนี้เย็น 6 โมง`.
        (Half::Early, Some(Part::Later)) => (3..=7).contains(&hour),
        (Half::Early, _) => false,
        // Nobody meets at three in the night.
        (Half::Open, None) => what == Use::Event && hour < 7,
    };
    if is_later {
        hour += 12;
    }
    civil::Time::new(hour, minute, 0, 0).ok()
}

/// The first day in a text, and the text without it.
pub(crate) fn without_day(text: &str) -> (Option<Day>, String) {
    match day(&plain(text)) {
        Some((place, day, _)) => (Some(day), cut(text, place)),
        None => (None, text.into()),
    }
}

/// Whether it is about more than one time, or about a day that nobody knows here.
pub(crate) fn is_repeated(text: &str) -> bool {
    let signs = plain(text);
    find(&signs, |scan: &mut Scan| {
        OTHER.iter().any(|word| if word.is_ascii() { scan.word(word) } else { scan.take(word) }).then_some(())
    })
    .is_some()
}

fn cut(text: &str, place: std::ops::Range<usize>) -> String {
    let (before, after) = (text.chars().take(place.start), text.chars().skip(place.end));
    before.chain([' ']).chain(after).collect()
}

/// Without the small words and the signs at its edges.
pub(crate) fn tidy(text: &str) -> String {
    let is_sign = |word: &str| !word.chars().any(char::is_alphanumeric);
    let is_small = |word: &str| {
        let word = word.trim_matches(|sign: char| matches!(sign, ',' | ':' | ';' | '-' | '.' | '!' | '?'));
        is_sign(word) && word.chars().all(|sign| sign.is_ascii_punctuation() || matches!(sign, '–' | '—'))
            || SMALL.contains(&word.to_lowercase().as_str())
    };
    let mut words: Vec<&str> = text.split_whitespace().collect();
    while words.last().is_some_and(|word| is_small(word)) {
        words.pop();
    }
    let first = words.iter().position(|word| !is_small(word)).unwrap_or(words.len());
    words[first..].join(" ").trim_matches([',', ';', ' ']).into()
}
