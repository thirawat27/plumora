//! Finds a day in a text, and says which one that is.

use std::ops::Range;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};

use crate::scan::{Scan, find};

/// Thai counts its years from another one on.
const SINCE_BUDDHA: i16 = 543;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Day {
    /// So many days from now.
    In(i8),
    /// The next one of the week, or the one of the next week.
    Of(Weekday, bool),
    /// The next one of a month with this number.
    Number(i8),
    /// A month and a day, and the year if it was said.
    Date(i8, i8, Option<i16>),
}

/// In which part of the day something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Morning,
    /// From noon on.
    Later,
    Night,
}

/// Longer ones before those that are a part of them.
const NEAR: [(&str, i8); 9] = [
    ("day after tomorrow", 2),
    ("tomorrow", 1),
    ("tmrw", 1),
    ("tmr", 1),
    ("today", 0),
    ("วันมะรืนนี้", 2),
    ("วันมะรืน", 2),
    ("มะรืนนี้", 2),
    ("มะรืน", 2),
];
const NEAR_THAI: [(&str, i8); 2] = [("พรุ่งนี้", 1), ("วันนี้", 0)];
/// Those of today.
const NOW: [(&str, Part); 10] = [
    ("this morning", Part::Morning),
    ("this afternoon", Part::Later),
    ("this evening", Part::Later),
    ("tonight", Part::Night),
    ("เช้านี้", Part::Morning),
    ("บ่ายนี้", Part::Later),
    ("เย็นนี้", Part::Later),
    ("ค่ำนี้", Part::Later),
    ("คืนนี้", Part::Night),
    ("ดึกนี้", Part::Night),
];
const PARTS: [(&str, Part); 9] = [
    ("morning", Part::Morning),
    ("afternoon", Part::Later),
    ("evening", Part::Later),
    ("night", Part::Night),
    ("เช้า", Part::Morning),
    ("บ่าย", Part::Later),
    ("เย็น", Part::Later),
    ("ค่ำ", Part::Later),
    ("กลางคืน", Part::Night),
];
const WEEK: [(&str, Weekday); 17] = [
    ("monday", Weekday::Monday),
    ("mon", Weekday::Monday),
    ("tuesday", Weekday::Tuesday),
    ("tues", Weekday::Tuesday),
    ("tue", Weekday::Tuesday),
    ("wednesday", Weekday::Wednesday),
    ("wed", Weekday::Wednesday),
    ("thursday", Weekday::Thursday),
    ("thurs", Weekday::Thursday),
    ("thur", Weekday::Thursday),
    ("thu", Weekday::Thursday),
    ("friday", Weekday::Friday),
    ("fri", Weekday::Friday),
    ("saturday", Weekday::Saturday),
    ("sat", Weekday::Saturday),
    ("sunday", Weekday::Sunday),
    ("sun", Weekday::Sunday),
];
const WEEK_THAI: [(&str, Weekday); 8] = [
    ("จันทร์", Weekday::Monday),
    ("อังคาร", Weekday::Tuesday),
    ("พุธ", Weekday::Wednesday),
    ("พฤหัสบดี", Weekday::Thursday),
    ("พฤหัส", Weekday::Thursday),
    ("ศุกร์", Weekday::Friday),
    ("เสาร์", Weekday::Saturday),
    // Without `วัน` before it, it can also be a week.
    ("อาทิตย์", Weekday::Sunday),
];
/// In English, in three letters, in Thai, and short in Thai.
const MONTHS: [[&str; 4]; 12] = [
    ["january", "jan", "มกราคม", "ม.ค."],
    ["february", "feb", "กุมภาพันธ์", "ก.พ."],
    ["march", "mar", "มีนาคม", "มี.ค."],
    ["april", "apr", "เมษายน", "เม.ย."],
    ["may", "may", "พฤษภาคม", "พ.ค."],
    ["june", "jun", "มิถุนายน", "มิ.ย."],
    ["july", "jul", "กรกฎาคม", "ก.ค."],
    ["august", "aug", "สิงหาคม", "ส.ค."],
    ["september", "sep", "กันยายน", "ก.ย."],
    ["october", "oct", "ตุลาคม", "ต.ค."],
    ["november", "nov", "พฤศจิกายน", "พ.ย."],
    ["december", "dec", "ธันวาคม", "ธ.ค."],
];

/// The first day in it, and the part of that day if it stands there too.
pub(crate) fn day(signs: &[char]) -> Option<(Range<usize>, Day, Option<Part>)> {
    let found = find(signs, |scan| {
        if let Some(part) = now(scan) {
            return Some((Day::In(0), Some(part)));
        }
        let day = scan.attempt(near).or_else(|| scan.attempt(of_week)).or_else(|| scan.attempt(date))?;
        Some((day, scan.attempt(part)))
    });
    found.map(|(place, (day, part))| (place, day, part))
}

/// Whether something stands there that somebody means as a day, such as `5/1` or `31 ก.พ.`, but that nobody can know.
pub(crate) fn is_unclear(signs: &[char]) -> bool {
    find(signs, |scan| {
        scan.digits(2).filter(|_| scan.is_edge())?;
        if scan.take("/") {
            return scan.digits(2).map(|_| ());
        }
        scan.spaces();
        scan.attempt(month).map(|_| ())
    })
    .is_some()
}

fn now(scan: &mut Scan) -> Option<Part> {
    scan.one_of(&NOW[..4]).or_else(|| NOW[4..].iter().find(|(word, _)| scan.take(word)).map(|(_, part)| *part))
}

fn part(scan: &mut Scan) -> Option<Part> {
    scan.spaces();
    scan.take("ตอน");
    scan.one_of(&PARTS[..4]).or_else(|| PARTS[4..].iter().find(|(word, _)| scan.take(word)).map(|(_, part)| *part))
}

fn near(scan: &mut Scan) -> Option<Day> {
    scan.word("the");
    scan.spaces();
    let found = scan.one_of(&NEAR[..5]);
    let thai =
        |scan: &mut Scan| NEAR[5..].iter().chain(&NEAR_THAI).find(|(word, _)| scan.take(word)).map(|(_, days)| *days);
    found.or_else(|| thai(scan)).map(Day::In)
}

fn on(scan: &mut Scan) {
    scan.word("on");
    scan.spaces();
}

fn of_week(scan: &mut Scan) -> Option<Day> {
    on(scan);
    let is_next = scan.word("next");
    if !is_next {
        scan.word("this");
    }
    scan.spaces();
    if let Some(day) = scan.one_of(&WEEK) {
        return Some(Day::Of(day, is_next));
    }
    let (is_apart, is_day) = (scan.is_apart(), scan.take("วัน"));
    let (_, day) = WEEK_THAI.iter().find(|(word, _)| scan.take(word))?;
    let is_next = scan.take("หน้า");
    let is_said = is_next || scan.take("นี้");
    // `จันทร์` can be a part of another word, and a name.
    let is_alone = is_apart && *day != Weekday::Sunday && (is_said || scan.is_apart());
    (is_day || is_alone).then_some(Day::Of(*day, is_next))
}

fn date(scan: &mut Scan) -> Option<Day> {
    if let Some(day) = scan.attempt(by_numbers) {
        return Some(day);
    }
    on(scan);
    scan.word("the");
    scan.spaces();
    if let Some(month) = scan.attempt(month) {
        scan.spaces();
        let (day, _) = scan.digits(2)?;
        ordinal(scan);
        scan.take(",");
        let day = i8::try_from(day).ok().filter(|_| scan.is_edge() && scan.next() != Some(':'))?;
        return dated(month, day, scan.attempt(year));
    }
    let is_day = scan.take("วันที่");
    if !is_day && !scan.is_edge() {
        return None;
    }
    scan.spaces();
    let (day, _) = scan.digits(2)?;
    let day = i8::try_from(day).ok()?;
    let is_ordinal = ordinal(scan);
    let month = scan.attempt(|scan| {
        scan.spaces();
        scan.word("of");
        scan.spaces();
        month(scan)
    });
    match month {
        Some(month) => dated(month, day, scan.attempt(year)),
        None if (is_day || is_ordinal) && scan.is_edge() => (1..=31).contains(&day).then_some(Day::Number(day)),
        None => None,
    }
}

/// `2027-01-05`.
fn by_numbers(scan: &mut Scan) -> Option<Day> {
    let (year, _) = scan.digits(4).filter(|(_, long)| *long == 4)?;
    let mut next = || (scan.take("-")).then(|| scan.digits(2)).flatten().and_then(|(it, _)| i8::try_from(it).ok());
    let (month, day) = (next()?, next()?);
    (scan.is_edge() && scan.next() != Some('-')).then(|| dated(month, day, Some(year)))?
}

/// Whether one stood there.
fn ordinal(scan: &mut Scan) -> bool {
    scan.attempt(|scan| (["st", "nd", "rd", "th"].iter().any(|end| scan.take(end)) && scan.is_edge()).then_some(()))
        .is_some()
}

fn month(scan: &mut Scan) -> Option<i8> {
    let fits = |scan: &mut Scan, [long, short, thai, thai_short]: &[&str; 4]| {
        scan.word(long)
            || scan.attempt(|scan| (scan.word(short)).then(|| scan.take("."))).is_some()
            || scan.take(thai)
            || scan.take(thai_short)
            || scan
                .attempt(|scan| (scan.take(thai_short.trim_end_matches('.')) && scan.is_apart()).then_some(()))
                .is_some()
    };
    (1..).zip(&MONTHS).find(|(_, names)| fits(scan, names)).map(|(number, _)| number)
}

fn year(scan: &mut Scan) -> Option<i16> {
    scan.spaces();
    let (year, _) = scan.digits(4).filter(|(_, long)| *long == 4)?;
    let year = if year > 2400 { year - SINCE_BUDDHA } else { year };
    ((2000..2200).contains(&year) && scan.is_edge() && scan.next() != Some(':')).then_some(year)
}

fn dated(month: i8, day: i8, year: Option<i16>) -> Option<Day> {
    // A year with a 29th of February.
    Date::new(2028, month, day).ok().map(|_| Day::Date(month, day, year))
}

/// Which days that can be, the first one first.
pub(crate) fn days(day: Day, today: Date) -> impl Iterator<Item = Date> {
    let (first, step) = match day {
        Day::In(days) => (today.checked_add(i64::from(days).days()).ok(), 0),
        Day::Of(weekday, is_next) => {
            let ahead = i64::from(today.weekday().until(weekday));
            let week = i64::from(7 - today.weekday().to_monday_zero_offset());
            let ahead = if is_next { week + i64::from(weekday.to_monday_zero_offset()) } else { ahead };
            (today.checked_add(ahead.days()).ok(), 7)
        }
        Day::Number(_) | Day::Date(..) => (None, 0),
    };
    // Not every month has a 31st, and the 29th of February comes back after eight years at the latest.
    let of_months = (0..14).filter_map(move |more: i32| {
        let Day::Number(day) = day else { return None };
        let month = i32::from(today.month()) - 1 + more;
        Date::new(today.year() + (month / 12) as i16, (month % 12 + 1) as i8, day).ok()
    });
    let of_years = (0..9).filter_map(move |more| match day {
        Day::Date(month, day, None) => Date::new(today.year() + more, month, day).ok(),
        Day::Date(month, day, Some(year)) if more == 0 => Date::new(year, month, day).ok(),
        _ => None,
    });
    let second = first.filter(|_| step > 0).and_then(|first| first.checked_add(step.days()).ok());
    first.into_iter().chain(second).chain(of_months).chain(of_years).filter(move |date| *date >= today)
}

#[cfg(test)]
#[path = "day_tests.rs"]
mod tests;
