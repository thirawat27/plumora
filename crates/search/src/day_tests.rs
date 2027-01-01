use jiff::civil::{Date, date};

use super::{Part, day, days, is_unclear};
use crate::scan::plain;

/// A Friday.
const TODAY: Date = date(2027, 1, 1);

fn on(text: &str) -> Option<(Date, Option<Part>)> {
    let (_, day, part) = day(&plain(text))?;
    Some((days(day, TODAY).next()?, part))
}

#[test]
fn days_are_read_in_both_languages() {
    for (text, year, month, day) in [
        ("today", 2027, 1, 1),
        ("วันนี้", 2027, 1, 1),
        ("tomorrow", 2027, 1, 2),
        ("ประชุมพรุ่งนี้", 2027, 1, 2),
        ("the day after tomorrow", 2027, 1, 3),
        ("มะรืน", 2027, 1, 3),
        ("วันมะรืนนี้", 2027, 1, 3),
        ("friday", 2027, 1, 1),
        ("on monday", 2027, 1, 4),
        ("next friday", 2027, 1, 8),
        ("next monday", 2027, 1, 4),
        ("กับทีมวันศุกร์", 2027, 1, 1),
        ("วันศุกร์หน้า", 2027, 1, 8),
        ("วันพฤหัสบดี", 2027, 1, 7),
        ("วันอาทิตย์นี้", 2027, 1, 3),
        ("นัด เสาร์นี้", 2027, 1, 2),
        ("วันที่ 5", 2027, 1, 5),
        ("วันที่๓๑", 2027, 1, 31),
        ("the 5th", 2027, 1, 5),
        ("5 ม.ค.", 2027, 1, 5),
        ("5 มี.ค. 2571", 2028, 3, 5),
        ("วันที่ 14 กุมภาพันธ์", 2027, 2, 14),
        ("jan 5", 2027, 1, 5),
        ("5th of march 2028", 2028, 3, 5),
        ("29 feb", 2028, 2, 29),
        ("2027-02-03", 2027, 2, 3),
    ] {
        assert_eq!(on(text), Some((date(year, month, day), None)), "{text}");
    }
}

#[test]
fn a_part_of_the_day_can_stand_beside_it() {
    for (text, part) in [
        ("พรุ่งนี้เช้า", Part::Morning),
        ("พรุ่งนี้ตอนเย็น", Part::Later),
        ("tomorrow evening", Part::Later),
        ("คืนนี้", Part::Night),
        ("tonight", Part::Night),
        ("this morning", Part::Morning),
    ] {
        assert_eq!(on(text).unwrap().1, Some(part), "{text}");
    }
}

#[test]
fn what_looks_like_a_day_is_none() {
    for text in [
        "",
        "5",
        "monitor",
        "sunny",
        "พระจันทร์",
        "จันทร์เจ้า",
        "อาทิตย์หน้า",
        "may",
        "marching 5",
        "30 feb",
        "31 ก.พ.",
        "วันที่ 40",
        "วันเกิด",
        "12 monkeys",
        "2027-13-01",
        "2026-01-01",
        "month",
    ] {
        assert_eq!(on(text), None, "{text}");
    }
}

#[test]
fn a_day_that_has_passed_comes_again() {
    let all = |text: &str| days(day(&plain(text)).unwrap().1, date(2027, 1, 31)).take(2).collect::<Vec<_>>();
    assert_eq!(all("วันที่ 31"), [date(2027, 1, 31), date(2027, 3, 31)]);
    assert_eq!(all("5 ม.ค."), [date(2028, 1, 5), date(2029, 1, 5)]);
    assert_eq!(all("sunday"), [date(2027, 1, 31), date(2027, 2, 7)]);
    assert_eq!(all("tomorrow"), [date(2027, 2, 1)]);
}

#[test]
fn some_days_are_meant_and_not_known() {
    for (text, is) in
        [("x 5/1", true), ("31 ก.พ.", true), ("30 feb", true), ("10 km", false), ("1/x", false), ("a", false)]
    {
        assert_eq!(is_unclear(&plain(text)), is, "{text}");
    }
}
