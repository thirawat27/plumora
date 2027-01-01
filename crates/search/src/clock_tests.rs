use super::{Clock, Half, clock};
use crate::scan::plain;

fn of(text: &str) -> Option<Clock> {
    clock(&plain(text)).map(|(_, clock)| clock)
}

fn time(text: &str) -> Option<(i8, i8)> {
    of(text).map(|clock| (clock.hour, clock.minute))
}

#[test]
fn thai_counts_its_hours_in_parts_of_the_day() {
    for (text, is) in [
        ("ตี 1", (1, 0)),
        ("ตีห้าครึ่ง", (5, 30)),
        ("6 โมงเช้า", (6, 0)),
        ("๑๑ โมงเช้า", (11, 0)),
        ("7 โมง", (7, 0)),
        ("10 โมง", (10, 0)),
        ("10โมงครึ่ง", (10, 30)),
        ("7 โมงเช้าครึ่ง", (7, 30)),
        ("7 โมงครึ่งเช้า", (7, 30)),
        ("สองโมงเช้า", (8, 0)),
        ("สิบเอ็ดโมง 20 นาที", (11, 20)),
        ("เที่ยง", (12, 0)),
        ("เที่ยงครึ่ง", (12, 30)),
        ("เที่ยงวัน", (12, 0)),
        ("บ่ายโมง", (13, 0)),
        ("บ่ายโมงครึ่ง", (13, 30)),
        ("บ่าย 2", (14, 0)),
        ("บ่ายสามโมงครึ่ง", (15, 30)),
        ("บ่าย 2:45", (14, 45)),
        ("3 โมง", (15, 0)),
        ("4 โมงเย็น", (16, 0)),
        ("หกโมงเย็น", (18, 0)),
        ("1 ทุ่ม", (19, 0)),
        ("ทุ่มครึ่ง", (19, 30)),
        ("ทุ่มนึง", (19, 0)),
        ("สามทุ่มครึ่ง", (21, 30)),
        ("5 ทุ่มตรง", (23, 0)),
        ("เที่ยงคืน", (0, 0)),
        ("เที่ยงคืนครึ่ง", (0, 30)),
        ("14.30 น.", (14, 30)),
        ("9 น", (9, 0)),
        ("๐๘:๐๐ น.", (8, 0)),
        ("13 นาฬิกา", (13, 0)),
        ("ปาร์ตี 3 ทุ่ม", (21, 0)),
    ] {
        assert_eq!(time(text), Some(is), "{text}");
    }
}

#[test]
fn english_has_two_halves() {
    for (text, is, half) in [
        ("at 10", (10, 0), Half::Open),
        ("3 pm", (15, 0), Half::Sure),
        ("3pm", (15, 0), Half::Sure),
        ("12 a.m.", (0, 0), Half::Sure),
        ("12:15 PM", (12, 15), Half::Sure),
        ("7:30", (7, 30), Half::Open),
        ("07:30", (7, 30), Half::Sure),
        ("19:30", (19, 30), Half::Sure),
        ("half past 7", (7, 30), Half::Open),
        ("quarter to 1 pm", (12, 45), Half::Sure),
        ("quarter to 8 pm", (19, 45), Half::Sure),
        ("quarter to 12 pm", (11, 45), Half::Sure),
        ("half past 12", (12, 30), Half::Sure),
        ("7 o'clock", (7, 0), Half::Open),
        ("at noon", (12, 0), Half::Sure),
        ("6 โมง", (6, 0), Half::Early),
        ("٧:٣٠ م", (19, 30), Half::Sure),
    ] {
        let found = of(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(((found.hour, found.minute), found.half), (is, half), "{text}");
    }
}

#[test]
fn what_looks_like_a_time_is_none() {
    for text in [
        "",
        "10",
        "10 นาที",
        "3 นก",
        "ตี 9",
        "ตีกลอง",
        "ปาร์ตี้ 3",
        "ทุ่มเท",
        "ดนตรี 5",
        "บ่าย",
        "เช้า",
        "6 ทุ่ม",
        "24 โมง",
        "1:02:03",
        "1.2.3",
        "v10:30",
        "25:00",
        "10:60",
        "13 pm",
        "10 amp",
        "at home",
        "look at 10downing",
        "chat 10",
        "atlas 10",
        "3.5",
        "ก่อนเที่ยง",
        "หลังเที่ยงคืน",
        "after noon",
        "afternoon",
        "ตอน 3",
        "8 โมงเย็น",
        "123:45",
        "10.305",
        "192.168.10.30",
    ] {
        assert_eq!(time(text), None, "{text}");
    }
}

#[test]
fn some_times_need_a_day_beside_them() {
    for text in ["noon", "midnight", "เที่ยง", "เที่ยงคืน", "10.30", "at 10 downing street"]
    {
        assert!(of(text).is_some_and(|clock| clock.is_weak), "{text}");
    }
    for text in ["at noon", "ตอนเที่ยง", "at 10", "at 10.30", "10:30", "เวลาเที่ยงคืน", "เที่ยงครึ่ง", "7 โมง"]
    {
        assert!(of(text).is_some_and(|clock| !clock.is_weak), "{text}");
    }
}

#[test]
fn it_says_where_it_stands() {
    let place = |text: &str| clock(&plain(text)).map(|(place, _)| place);
    assert_eq!(place("go at 10 now"), Some(3..8));
    assert_eq!(place("กินตอน 10 โมงนะ"), Some(3..13));
}
