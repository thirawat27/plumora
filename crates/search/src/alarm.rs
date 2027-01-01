//! What somebody types who wants to be woken at a time: `alarm 7:30`, `wake me at 6 am`, or `ตั้งปลุก 7:30`.

use jiff::civil::{Date, DateTime, Time};

use crate::day::days;
use crate::fold::{digit, fold};
use crate::when::{Use, When, is_repeated, tidy, when, without_day};

/// Longer ones before those that are a part of them.
const NAMES: [&str; 13] = [
    "set an alarm",
    "set alarm",
    "alarm clock",
    "alarm",
    "wake me up",
    "wake me",
    "ตั้งนาฬิกาปลุก",
    "นาฬิกาปลุก",
    "ตั้งปลุก",
    "ปลุก",
    "ضبط منبه",
    "منبه",
    "أيقظني",
];
/// Words that say nothing.
const SMALL: [&str; 9] = ["at", "for", "to", "in", "ตอน", "เวลา", "ที่", "في", "الساعة"];
const MORNING: [&str; 4] = ["am", "a.m.", "ص", "صباحا"];
const EVENING: [&str; 4] = ["pm", "p.m.", "م", "مساء"];
/// Behind the time in Thai.
const HOUR: [&str; 2] = ["น.", "น"];

/// When an alarm is to ring, and what for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wake {
    pub hour: i8,
    pub minute: i8,
    /// The day, if somebody has said one. Else it is the next time that a clock shows this.
    pub date: Option<Date>,
    /// It can be empty.
    pub name: String,
}

pub fn wake(text: &str, now: DateTime) -> Option<Wake> {
    let rest = named(text.trim())?;
    if let Some(When { at, has_day, rest }) = when(rest, now, Use::Alarm) {
        let time = at.time();
        let date = has_day.then(|| at.date());
        return Some(Wake { hour: time.hour(), minute: time.minute(), date, name: rest });
    }
    if is_repeated(rest) {
        return None;
    }
    // Behind the word for an alarm a number is enough.
    let (day, left) = without_day(rest);
    let (hour, minute, name) = after(&left)?;
    let time = Time::new(hour, minute, 0, 0).ok()?;
    let date = match day {
        Some(day) => {
            Some(days(day, now.date()).find(|day| day.to_datetime(time) > now).or_else(|| now.date().tomorrow().ok())?)
        }
        None => None,
    };
    Some(Wake { hour, minute, date, name: tidy(&name) })
}

/// What stands behind the word for an alarm.
fn named(text: &str) -> Option<&str> {
    NAMES.iter().find_map(|name| without(text, name))
}

/// A number or a time at the start, and the rest.
fn after(rest: &str) -> Option<(i8, i8, String)> {
    let mut words = rest.split_whitespace().skip_while(|word| is_one_of(word, &SMALL)).peekable();
    let first: String = words.next()?.chars().map(|sign| digit(sign).unwrap_or(sign)).collect();
    // `7:30pm` is one word, and `7:30 pm` two.
    let end = first.find(|sign: char| !sign.is_ascii_digit() && !matches!(sign, ':' | '.')).unwrap_or(first.len());
    let (time, mut half) = (&first[..end], first[end..].to_string());
    if half.is_empty()
        && let Some(word) = words.next_if(|word| [&MORNING[..], &EVENING, &HOUR].iter().any(|all| is_one_of(word, all)))
    {
        half = word.into();
    }
    let time = time.trim_end_matches('.');
    let (hour, minute) = time.split_once([':', '.']).unwrap_or((time, "0"));
    let (mut hour, minute): (i8, i8) = (hour.parse().ok()?, minute.parse().ok()?);
    if is_one_of(&half, &MORNING) || is_one_of(&half, &EVENING) {
        hour = (1..=12).contains(&hour).then_some(hour % 12)?;
        hour += if is_one_of(&half, &EVENING) { 12 } else { 0 };
    } else if !half.is_empty() && !is_one_of(&half, &HOUR) {
        // Such as `10min`, which is a timer.
        return None;
    }
    let is_time = (0..24).contains(&hour) && (0..60).contains(&minute);
    let name: Vec<&str> = words.collect();
    // `10 min` is a while, and no time with a name.
    let is_while = name.first().is_some_and(|word| crate::timer::while_of(&format!("1 {word}")).is_some());
    (is_time && !is_while).then(|| (hour, minute, name.join(" ")))
}

fn is_one_of(word: &str, all: &[&str]) -> bool {
    all.iter().any(|one| fold(one) == fold(word))
}

/// What stands behind the name, if it stands in front.
fn without<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (start, rest) = text.split_at_checked(name.len())?;
    let is_name = start.to_lowercase() == name;
    // Thai has no spaces between its words.
    let is_word = !name.is_ascii() || rest.starts_with(char::is_whitespace);
    (is_name && is_word).then_some(rest)
}

#[cfg(test)]
mod tests {
    use jiff::civil::{DateTime, date};

    use super::{Wake, wake};

    /// A Friday.
    const NOW: DateTime = date(2027, 1, 1).at(8, 0, 0, 0);

    fn alarm(text: &str) -> Option<(i8, i8, String)> {
        wake(text, NOW).filter(|wake| wake.date.is_none()).map(|wake| (wake.hour, wake.minute, wake.name))
    }

    #[test]
    fn a_time_is_read_as_people_write_it() {
        for (text, time) in [
            ("alarm 7:30", (7, 30, "")),
            ("Alarm at 7:30 pm Tea with Ann", (19, 30, "Tea with Ann")),
            ("set an alarm for 6am", (6, 0, "")),
            ("wake me up at 12 am", (0, 0, "")),
            ("alarm 19.05", (19, 5, "")),
            ("ตั้งปลุก๗:๓๐ น. ไปทำงาน", (7, 30, "ไปทำงาน")),
            ("นาฬิกาปลุก 6", (6, 0, "")),
            ("منبه ٧:٣٠ م", (19, 30, "")),
        ] {
            assert_eq!(alarm(text), Some((time.0, time.1, time.2.to_string())), "{text}");
        }
        let others =
            ["alarm", "alarm 10 min", "alarm 10min", "alarm 25:00", "alarm 13 pm", "7:30", "alarms 7", "alarm x"];
        for other in others {
            assert_eq!(alarm(other), None, "{other}");
        }
    }
    #[test]
    fn a_plain_sentence_is_enough() {
        for (text, hour, minute, day, name) in [
            ("ปลุก 7 โมง", 7, 0, None, ""),
            ("ปลุกหน่อย 6 โมงครึ่ง", 6, 30, None, ""),
            ("ปลุกตีห้า", 5, 0, None, ""),
            ("ปลุกตอนเที่ยง กินยา", 12, 0, None, "กินยา"),
            ("wake me at 7", 7, 0, None, ""),
            ("wake me up at half past 6", 6, 30, None, ""),
            ("ปลุกพรุ่งนี้ 6 โมงครึ่ง", 6, 30, Some(2), ""),
            ("ปลุกพรุ่งนี้เย็น 6 โมง", 18, 0, Some(2), ""),
            ("wake me tomorrow at 7", 7, 0, Some(2), ""),
            ("wake me at 3 tomorrow", 3, 0, Some(2), ""),
            ("alarm 5 tomorrow", 5, 0, Some(2), ""),
            ("alarm monday 7:30 Work", 7, 30, Some(4), "Work"),
            ("ปลุกวันที่ 5 ตี 4 ไปสนามบิน", 4, 0, Some(5), "ไปสนามบิน"),
            // That has passed today.
            ("ปลุกวันนี้ 7 โมง", 7, 0, Some(2), ""),
            ("alarm today 7", 7, 0, Some(2), ""),
        ] {
            let date = day.map(|day| date(2027, 1, day));
            assert_eq!(wake(text, NOW), Some(Wake { hour, minute, date, name: name.into() }), "{text}");
        }
        for other in
            ["ปลุก", "ปลุกใจ", "ปลุกทุกวัน 7 โมง", "alarm every day 7:30", "ปลุกพรุ่งนี้", "alarm 10 min", "ปลุกอีก 10 นาที"]
        {
            assert_eq!(wake(other, NOW), None, "{other}");
        }
    }
}
