//! What somebody types who plans something: `meeting tomorrow at 10`, or `ประชุมพรุ่งนี้ 10 โมง`.

use jiff::civil::DateTime;

use crate::scan::plain;
use crate::when::{Use, When, when};

/// What may stand before the name, and is no part of it.
const BEFORE: [&str; 13] = [
    "remind me to ",
    "remind me of ",
    "remind me about ",
    "add an event ",
    "add event ",
    "new event ",
    "create event ",
    "เพิ่มกิจกรรม",
    "สร้างกิจกรรม",
    "เพิ่มนัด",
    "เตือนให้",
    "เตือนว่า",
    "เตือนเรื่อง",
];

/// Something that begins then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub title: String,
    pub from: DateTime,
}

/// Nothing without a name and a time of the day. Without a day it is the next time that the clock shows this.
pub fn plan(text: &str, now: DateTime) -> Option<Plan> {
    let text = text.trim();
    if text.contains("://") || text.starts_with(['/', '~']) {
        return None;
    }
    let When { at, has_day, rest } = when(text, now, Use::Event)?;
    if !has_day && rest.split_whitespace().any(is_file) {
        return None;
    }
    let small = plain(&rest);
    let before = BEFORE.iter().find(|before| {
        let mut signs = small.iter();
        before.chars().all(|sign| signs.next() == Some(&sign))
    });
    let title: String = rest.chars().skip(before.map_or(0, |before| before.chars().count())).collect();
    let title = title.trim();
    title.chars().any(char::is_alphabetic).then(|| Plan { title: title.into(), from: at })
}

/// `10:30.mp3`, and other names that end like one of a file.
fn is_file(word: &str) -> bool {
    word.rsplit_once('.').is_some_and(|(_, end)| {
        (2..=5).contains(&end.len())
            && end.bytes().all(|sign| sign.is_ascii_alphanumeric())
            && end.bytes().any(|sign| sign.is_ascii_alphabetic())
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::{DateTime, date};

    use super::plan;

    /// A Friday.
    const NOW: DateTime = date(2027, 1, 1).at(11, 20, 0, 0);

    #[test]
    fn a_plan_is_read_as_people_say_it() {
        for (text, title, day, hour, minute) in [
            ("ประชุมพรุ่งนี้ 10 โมง", "ประชุม", 2, 10, 0),
            ("ประชุมกับทีมวันศุกร์บ่าย 2", "ประชุมกับทีม", 1, 14, 0),
            ("meeting tomorrow at 10", "meeting", 2, 10, 0),
            ("lunch friday 12:30", "lunch", 1, 12, 30),
            ("Lunch with Ann on Monday at noon", "Lunch with Ann", 4, 12, 0),
            ("พรุ่งนี้บ่ายสามโมงครึ่ง นัดหมอฟัน", "นัดหมอฟัน", 2, 15, 30),
            ("กินข้าวเที่ยงวันอาทิตย์", "กินข้าว", 3, 12, 0),
            ("ดูหนังคืนนี้ 2 ทุ่ม", "ดูหนัง", 1, 20, 0),
            ("ดูบอลคืนนี้ตี 2", "ดูบอล", 2, 2, 0),
            ("วิ่งพรุ่งนี้เย็น 6 โมง", "วิ่ง", 2, 18, 0),
            ("วิ่ง 6 โมงเย็นนะ", "วิ่ง", 1, 18, 0),
            ("จ่ายค่าน้ำวันที่ 5 เวลา ๑๐.๓๐ น.", "จ่ายค่าน้ำ", 5, 10, 30),
            ("สอบ 5 ม.ค. 9 โมงเช้า", "สอบ", 5, 9, 0),
            ("call mum at 3", "call mum", 1, 15, 0),
            ("gym tomorrow morning at 6", "gym", 2, 6, 0),
            ("dinner tomorrow evening at 8", "dinner", 2, 20, 0),
            ("remind me to call Bob tomorrow at 9", "call Bob", 2, 9, 0),
            ("Tea, 4 pm", "Tea", 1, 16, 0),
            // Without a day it is today, or tomorrow if that has passed.
            ("ประชุม 15:00", "ประชุม", 1, 15, 0),
            ("ประชุม 10 โมง", "ประชุม", 2, 10, 0),
            ("standup 9:30", "standup", 2, 9, 30),
            // The Friday of today has passed at ten.
            ("ประชุมวันศุกร์ 10 โมง", "ประชุม", 8, 10, 0),
            ("meeting next friday at 2pm", "meeting", 8, 14, 0),
        ] {
            let found = plan(text, NOW).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(
                (found.title.as_str(), found.from),
                (title, date(2027, 1, day).at(hour, minute, 0, 0)),
                "{text}"
            );
        }
    }

    #[test]
    fn a_search_is_no_plan() {
        for text in [
            "",
            "firefox",
            "Files",
            "7-Zip",
            "Visual Studio Code",
            "monday",
            "ประชุม",
            "ประชุมพรุ่งนี้",
            "meeting tomorrow",
            "10:30",
            "10 โมง",
            "พรุ่งนี้ 10 โมง",
            "3 pm",
            "tomorrow at 10",
            "Half-Life 2",
            "Cyberpunk 2077",
            "1+1",
            "10 km",
            "5 ft in cm",
            "midnight commander",
            "high noon",
            "เที่ยงคืน",
            "เพลงเที่ยงคืน",
            "ไฟล์งาน 10",
            "chapter 10",
            "report 2027-01-05",
            "recording 10:30.mp3",
            "midnight.mp3",
            "https://a.org/10:30",
            "/home/a/10:30 b",
            "version 1.10.30",
            "ubuntu 24.04",
            "coffee 12.50",
            "node 20.10",
            "นารูโตะ ตอน 3",
            "ปาร์ตี้ 3",
            "ทุ่มเท",
            "ดนตรี 5",
            "sun",
            "may",
            "look at me",
            "meeting next week at 10",
            "ประชุมทุกวันศุกร์ 10 โมง",
            "ประชุมอาทิตย์หน้า 10 โมง",
            "work tomorrow 10:00-11:30",
            "งานก่อนเที่ยง",
            "24/7",
            "windows 11",
            "iso 8601",
            "งาน 31 ก.พ. 10:00",
            "meeting 5/1 10:00",
        ] {
            assert_eq!(plan(text, NOW), None, "{text}");
        }
        assert_eq!(plan(&"long 10:30 ".repeat(1000), NOW), None);
    }

    #[test]
    fn nothing_that_somebody_types_breaks_it() {
        let text = "ประชุมพรุ่งนี้ตี 5 at half past 31 ม.ค. 9999 on 29 feb -12:30 ครึ่ง٣:٣٠👩‍🚀";
        let signs: Vec<char> = text.chars().collect();
        for from in 0..signs.len() {
            for to in from..=signs.len() {
                plan(&signs[from..to].iter().collect::<String>(), DateTime::MAX);
            }
        }
    }
}
