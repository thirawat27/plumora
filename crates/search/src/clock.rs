//! Finds a time of the day in a text, in English and in the way in which Thai counts the hours.

use std::ops::Range;

use crate::scan::{Scan, find, is_thai};

/// What was said of the hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Half {
    /// It is this one of the 24.
    Sure,
    /// It can be before noon or after it, as in `at 3`.
    Open,
    /// The same, but as in `6 โมง` it is usually the one in the morning.
    Early,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Clock {
    pub hour: i8,
    pub minute: i8,
    pub half: Half,
    /// It can also be something else, unless a day stands beside it.
    pub is_weak: bool,
}

const MORNING: [&str; 5] = ["am", "a.m.", "a.m", "صباحا", "ص"];
const EVENING: [&str; 5] = ["pm", "p.m.", "p.m", "مساء", "م"];
/// It says something about the time, but is none.
const NEAR: [&str; 5] = ["ก่อน", "หลัง", "before", "after", "since"];

pub(crate) fn clock(signs: &[char]) -> Option<(Range<usize>, Clock)> {
    find(signs, |scan| {
        let before = signs[..scan.at].iter().rposition(|sign| !sign.is_whitespace()).map_or(0, |last| last + 1);
        let is_near = NEAR
            .iter()
            .any(|word| before.checked_sub(word.chars().count()).is_some_and(|from| Scan::new(signs, from).take(word)));
        if is_near { None } else { read(scan) }
    })
}

/// The one that begins here.
fn read(scan: &mut Scan) -> Option<Clock> {
    let is_at = scan.attempt(|scan| {
        let is = scan.word("at") || scan.take("@") || scan.word("الساعة");
        scan.spaces();
        is.then_some(())
    });
    if is_at.is_some() {
        return scan.attempt(named).or_else(|| scan.attempt(digits)).or_else(|| scan.attempt(bare)).map(|clock| {
            Clock {
                // `at 10` is enough, but only where nothing comes after it.
                is_weak: clock.is_weak && clock.half == Half::Open && !scan.is_end(),
                ..clock
            }
        });
    }
    let is_when = scan.take("ตอน") || scan.take("เวลา");
    scan.spaces();
    let found = scan.attempt(named).or_else(|| scan.attempt(thai)).or_else(|| scan.attempt(digits))?;
    Some(Clock { is_weak: found.is_weak && !is_when, ..found })
}

fn sure(hour: i8, minute: i8) -> Option<Clock> {
    let is_time = (0..24).contains(&hour) && (0..60).contains(&minute);
    is_time.then_some(Clock { hour, minute, half: Half::Sure, is_weak: false })
}

/// `noon`, and `half past 7`.
fn named(scan: &mut Scan) -> Option<Clock> {
    if let Some(hour) = scan.one_of(&[("noon", 12), ("midday", 12), ("midnight", 0)]) {
        return Some(Clock { is_weak: true, ..sure(hour, 0)? });
    }
    let more = scan.one_of(&[("half past", 30), ("quarter past", 15), ("quarter to", -15)])?;
    scan.spaces();
    let (hour, _) = scan.digits(2)?;
    let hour = i8::try_from(hour).ok().filter(|hour| (1..=12).contains(hour) && scan.is_edge())?;
    let of_day = with_half(scan, hour);
    let all = (i16::from(of_day.unwrap_or(hour % 12)) * 60 + more).rem_euclid(24 * 60);
    let (hour, minute) = ((all / 60) as i8, (all % 60) as i8);
    if of_day.is_some() { sure(hour, minute) } else { open((hour + 11) % 12 + 1, minute) }
}

/// `10:30`, `3 pm`, `14.30 น.` and `7 o'clock`.
fn digits(scan: &mut Scan) -> Option<Clock> {
    // `30` in `1.10.30` is a part of something else.
    if !scan.is_edge() || scan.before().is_some_and(|sign| matches!(sign, ':' | '.' | '/' | ',')) {
        return None;
    }
    let (hour, long) = scan.digits(2)?;
    let hour = i8::try_from(hour).ok()?;
    let (minute, is_dot) = match scan.next() {
        Some(sign @ (':' | '.')) => scan.attempt(|scan| {
            scan.at += 1;
            let minute = scan.attempt(|scan| scan.digits(2).filter(|(_, long)| *long == 2))?.0;
            // `1:02:03` is no time of the day, and `1.02.03` no number that anybody would want here.
            let goes_on = matches!(scan.next(), Some(':' | '/')) || scan.attempt(|scan| dot_digit(scan)).is_some();
            (!goes_on).then_some((i8::try_from(minute).ok(), sign == '.'))
        })?,
        _ => (None, false),
    };
    if let Some(hour) = with_half(scan, hour) {
        return sure(hour, minute.unwrap_or(0));
    }
    let is_thai_clock = scan.then("นาฬิกา")
        || scan.then("น.")
        || scan.attempt(|scan| (scan.then("น") && !scan.next().is_some_and(is_thai)).then_some(())).is_some();
    if is_thai_clock {
        return sure(hour, minute.unwrap_or(0));
    }
    if minute.is_none() && (scan.then("o'clock") || scan.then("o’clock")) {
        return open(hour, 0);
    }
    let minute = minute.filter(|_| scan.is_edge())?;
    let clock = if long == 2 && hour < 10 { sure(hour, minute)? } else { open(hour, minute)? };
    Some(Clock { is_weak: is_dot, ..clock })
}

fn dot_digit(scan: &mut Scan) -> Option<()> {
    (scan.take(".") && scan.next().is_some_and(|sign| sign.is_ascii_digit())).then_some(())
}

/// Only a number, which needs a word before it.
fn bare(scan: &mut Scan) -> Option<Clock> {
    let (hour, _) = scan.digits(2)?;
    let is_over = scan.next().is_none_or(|sign| sign.is_whitespace() || matches!(sign, ',' | '!' | '?'));
    is_over.then_some(Clock { is_weak: true, ..open(i8::try_from(hour).ok()?, 0)? })
}

fn open(hour: i8, minute: i8) -> Option<Clock> {
    let half = if (1..12).contains(&hour) { Half::Open } else { Half::Sure };
    Some(Clock { half, ..sure(hour, minute)? })
}

/// The hour of the 24, if `am` or `pm` stands here. One such as `13 pm` is none.
fn with_half(scan: &mut Scan, hour: i8) -> Option<i8> {
    let one_of = |scan: &mut Scan, all: &[&str]| {
        scan.attempt(|scan| {
            scan.spaces();
            (all.iter().any(|word| scan.take(word)) && scan.is_edge()).then_some(())
        })
        .is_some()
    };
    let more = if one_of(scan, &MORNING) {
        0
    } else if one_of(scan, &EVENING) {
        12
    } else {
        return None;
    };
    // A wrong one is no time at all, whoever looks at it.
    Some(if (1..=12).contains(&hour) { hour % 12 + more } else { -1 })
}

/// `ตี 5`, `7 โมงเช้า`, `บ่าย 2`, `สองทุ่มครึ่ง`.
fn thai(scan: &mut Scan) -> Option<Clock> {
    if scan.take("เที่ยงคืน") {
        let minute = minutes(scan);
        return Some(Clock { is_weak: minute == 0, ..sure(0, minute)? });
    }
    if scan.take("เที่ยง") {
        let is_day = scan.attempt(|scan| (scan.take("วัน") && scan.is_apart()).then_some(())).is_some();
        let minute = minutes(scan);
        return Some(Clock { is_weak: minute == 0 && !is_day, ..sure(12, minute)? });
    }
    if scan.take("ตี") {
        scan.spaces();
        let hour = scan.number().filter(|hour| (1..=5).contains(hour))?;
        // That was a word that ends like this.
        if ["โมง", "ทุ่ม", ":", "."].iter().any(|word| scan.attempt(|scan| scan.then(word).then_some(())).is_some())
        {
            return None;
        }
        return sure(hour, minutes(scan));
    }
    if scan.take("บ่าย") {
        if scan.take("โมง") {
            return sure(13, minutes(scan));
        }
        scan.spaces();
        let hour = scan.number().filter(|hour| (1..=5).contains(hour))?;
        if scan.take(":") || scan.take(".") {
            let (minute, _) = scan.digits(2).filter(|(_, long)| *long == 2)?;
            return sure(hour + 12, i8::try_from(minute).ok()?);
        }
        scan.then("โมง");
        return sure(hour + 12, minutes(scan));
    }
    if scan.take("ทุ่ม") {
        let minute = if scan.take("ครึ่ง") { 30 } else { 0 };
        let is_one = minute > 0 || scan.take("หนึ่ง") || scan.take("นึง") || scan.take("ตรง");
        return is_one.then(|| sure(19, minute))?;
    }
    let hour = scan.number()?;
    scan.spaces();
    if scan.take("ทุ่ม") {
        return (1..=5).contains(&hour).then(|| sure(hour + 18, minutes(scan)))?;
    }
    if !scan.take("โมง") {
        return None;
    }
    // `7 โมงครึ่ง` and `7 โมงเช้าครึ่ง` are the same.
    let before = minutes(scan);
    let (is_morning, is_evening) = (scan.then("เช้า"), scan.then("เย็น"));
    let minute = if before > 0 { before } else { minutes(scan) };
    match hour {
        // The old way counts again from seven on.
        1..=5 if is_morning => sure(hour + 6, minute),
        6..=11 if is_morning => sure(hour, minute),
        3..=7 if is_evening => sure(hour + 12, minute),
        _ if is_morning || is_evening => None,
        1..=5 => sure(hour + 12, minute),
        6..=11 => Some(Clock { half: Half::Early, ..sure(hour, minute)? }),
        12..=23 => sure(hour, minute),
        _ => None,
    }
}

/// What stands behind an hour of Thai: half of one, some minutes, or nothing.
fn minutes(scan: &mut Scan) -> i8 {
    if scan.then("ครึ่ง") {
        return 30;
    }
    let some = scan.attempt(|scan| {
        scan.spaces();
        let minute = scan.number().filter(|minute| (1..60).contains(minute))?;
        scan.then("นาที").then_some(minute)
    });
    if some.is_none() {
        scan.then("ตรง");
    }
    some.unwrap_or(0)
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
