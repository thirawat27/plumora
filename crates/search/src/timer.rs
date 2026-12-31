//! What somebody types who wants to be told after a while: `timer 10 min`, or `จับเวลา 5 นาที`.

use crate::fold::fold;
use crate::number;
use crate::units::{Kind, called};

/// Longer ones before those that are a part of them.
const NAMES: [&str; 13] = [
    "countdown",
    "set timer",
    "timer",
    "remind me",
    "alarm",
    "ตั้งเวลาถอยหลัง",
    "นับเวลาถอยหลัง",
    "นับถอยหลัง",
    "ตัวจับเวลา",
    "ตั้งเวลา",
    "จับเวลา",
    "مؤقت",
    "منبه",
];
/// Words that say nothing.
const SMALL: [&str; 10] = ["set", "a", "an", "for", "in", "of", "and", "after", "อีก", "لمدة"];
const LONGEST: f64 = 7.0 * 24.0 * 60.0 * 60.0;

/// Whether somebody asks for a timer, and for how many seconds, if that is said.
pub fn timer(text: &str) -> Option<Option<u32>> {
    let text = fold(text);
    let (place, name) = NAMES.iter().map(|name| fold(name)).find_map(|name| Some((text.find(&name)?, name)))?;
    let rest = format!("{} {}", &text[..place], &text[place + name.len()..]);
    let words: Vec<&str> = rest.split_whitespace().filter(|word| !SMALL.iter().any(|it| fold(it) == **word)).collect();
    if words.is_empty() {
        return Some(None);
    }
    Some(Some(while_of(&words.join(" "))?))
}

/// How many seconds this is: `10`, which are minutes, `1:30`, `90 s` or `1 h 30 min`.
pub fn while_of(text: &str) -> Option<u32> {
    let text = text.trim();
    let seconds = by_colons(text).or_else(|| by_units(text))?.round();
    (1.0..=LONGEST).contains(&seconds).then_some(seconds as u32)
}

/// `1:30` are minutes and seconds, and `1:30:00` begins with hours.
fn by_colons(text: &str) -> Option<f64> {
    let parts: Vec<&str> = text.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0.0, |all, part| {
        let (number, long) = number::read(part)?;
        (long == part.len() && number.fract() == 0.0).then_some(all * 60.0 + number)
    })
}

fn by_units(text: &str) -> Option<f64> {
    let (mut all, mut rest, mut is_first) = (0.0, text, true);
    while !rest.is_empty() {
        let (number, long) = number::read(rest)?;
        rest = rest[long..].trim_start();
        let end = rest.char_indices().find(|(_, sign)| crate::fold::digit(*sign).is_some() || sign.is_ascii_digit());
        let (name, after) = rest.split_at(end.map_or(rest.len(), |(place, _)| place));
        let seconds = match name.trim() {
            "" if is_first && after.is_empty() => 60.0,
            // Elsewhere it is a meter.
            "m" | "น" | "น." => 60.0,
            name => called(name).filter(|unit| unit.kind == Kind::Time)?.is(),
        };
        (all, rest, is_first) = (all + number * seconds, after, false);
    }
    (!is_first).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::{timer, while_of};

    #[test]
    fn a_timer_is_asked_for_in_many_ways() {
        for (text, seconds) in [
            ("timer 10", 600),
            ("10 min timer", 600),
            ("Timer 1:30", 90),
            ("timer 1:00:00", 3600),
            ("set a timer for 1 h 30 min", 5400),
            ("timer 1h30m", 5400),
            ("countdown 45 sec", 45),
            ("จับเวลา 5 นาที", 300),
            ("ตั้งเวลา๑๐นาที", 600),
            ("นับถอยหลัง 1 ชั่วโมง 15 นาที", 4500),
            ("مؤقت ١٠ دقائق", 600),
            ("timer 1.5 h", 5400),
        ] {
            assert_eq!(timer(text), Some(Some(seconds)), "{text}");
        }
        assert_eq!((timer("timer"), timer("จับเวลา")), (Some(None), Some(None)));
        for other in ["10 min", "timer 5 km", "timers.txt", "egg", "", "timer 0", "timer 3 weeks", "timer x"] {
            assert_eq!(timer(other), None, "{other}");
        }
    }

    #[test]
    fn a_while_needs_no_word_before_it() {
        assert_eq!((while_of("90s"), while_of("2 h"), while_of("5")), (Some(90), Some(7200), Some(300)));
        assert_eq!((while_of(""), while_of("1:x"), while_of("10 5")), (None, None, None));
    }
}
