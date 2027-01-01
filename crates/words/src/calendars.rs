//! What other calendars call a day, to stand beside the usual one. None of them guesses: a day for which nobody has
//! settled it yet has no name.

mod chinese;
mod islamic;
mod moon;
mod thai;

use jiff::civil::Date;

use crate::words::{Words, to_say};
use thai::Feast;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calendar {
    Chinese,
    /// Of the moon, with the holy days of the Buddhists.
    Thai,
    /// Umm al-Qura, that of Saudi Arabia.
    Islamic,
}

/// A day in another calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beside {
    /// For where there is little room, such as `15`, or `1/8` at the beginning of a month.
    pub short: String,
    pub long: String,
    pub is_holy: bool,
}

const MONTHS: [&str; 12] = [
    to_say("Muharram"),
    to_say("Safar"),
    to_say("Rabi I"),
    to_say("Rabi II"),
    to_say("Jumada I"),
    to_say("Jumada II"),
    to_say("Rajab"),
    to_say("Shaban"),
    to_say("Ramadan"),
    to_say("Shawwal"),
    to_say("Dhu al-Qadah"),
    to_say("Dhu al-Hijjah"),
];

impl Words {
    /// Nothing for a day that this calendar does not know.
    pub fn beside(&self, date: Date, calendar: Calendar) -> Option<Beside> {
        match calendar {
            Calendar::Chinese => self.chinese(date),
            Calendar::Thai => self.thai(date),
            Calendar::Islamic => self.islamic(date),
        }
    }

    fn chinese(&self, date: Date) -> Option<Beside> {
        let it = chinese::day(date)?;
        let (day, month) = (it.day.to_string(), it.month.to_string());
        let values = [("day", day.as_str()), ("month", month.as_str())];
        let long = match (it.month, it.day, it.is_second) {
            (1, 1, _) => self.say("Chinese New Year").into(),
            (_, _, false) => self.fill("Day {day} of Chinese month {month}", &values),
            (_, _, true) => self.fill("Day {day} of the second Chinese month {month}", &values),
        };
        Some(Beside { short: short(it.day, it.month), long, is_holy: false })
    }

    fn thai(&self, date: Date) -> Option<Beside> {
        let it = thai::day(date)?;
        let day = it.day.to_string();
        let month = if it.is_second { "8-8".into() } else { it.month.to_string() };
        let values = [("day", day.as_str()), ("month", month.as_str())];
        let (short, mut long) = if it.is_waning {
            (self.fill("wane {day}", &values), self.fill("Waning {day}, month {month}", &values))
        } else {
            (self.fill("wax {day}", &values), self.fill("Waxing {day}, month {month}", &values))
        };
        let name = match it.feast {
            Some(Feast::Makha) => to_say("Makha Bucha"),
            Some(Feast::Visakha) => to_say("Visakha Bucha"),
            Some(Feast::Asalha) => to_say("Asalha Bucha"),
            None => to_say("Buddhist holy day"),
        };
        if it.is_holy {
            long = format!("{} · {long}", self.say(name));
        }
        Some(Beside { short, long, is_holy: it.is_holy })
    }

    fn islamic(&self, date: Date) -> Option<Beside> {
        let it = islamic::day(date)?;
        let (day, year) = (it.day.to_string(), it.year.to_string());
        let month = self.say(MONTHS[it.month as usize - 1]);
        let long = self.fill("{day} {month} {year} AH", &[("day", &day), ("month", month), ("year", &year)]);
        Some(Beside { short: short(it.day, it.month), long, is_holy: false })
    }
}

/// The first day of a month says which month it is.
fn short(day: i32, month: i32) -> String {
    if day == 1 { format!("1/{month}") } else { day.to_string() }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::Calendar;
    use crate::{Language, Words};

    #[test]
    fn a_day_has_its_name_in_each_language() {
        let words = |code| Words::with(Language::from_locale(code), &[]);
        let long = |code, day, calendar| words(code).beside(day, calendar).unwrap().long;
        let (english, thai) = ("en_US.UTF-8", "th_TH.UTF-8");
        assert_eq!(long(english, date(2026, 2, 17), Calendar::Chinese), "Chinese New Year");
        assert_eq!(long(english, date(2025, 7, 26), Calendar::Chinese), "Day 2 of the second Chinese month 6");
        assert_eq!(long(english, date(2026, 2, 18), Calendar::Islamic), "1 Ramadan 1447 AH");
        assert_eq!(long(thai, date(2026, 5, 31), Calendar::Thai), "วันวิสาขบูชา · ขึ้น 15 ค่ำ เดือน 7");
        assert_eq!(long(thai, date(2026, 7, 30), Calendar::Thai), "แรม 1 ค่ำ เดือน 8-8");
        let short = |day, calendar| words(thai).beside(day, calendar).unwrap().short;
        assert_eq!(short(date(2026, 5, 31), Calendar::Thai), "ขึ้น 15");
        assert_eq!(short(date(2026, 2, 18), Calendar::Islamic), "1/9");
        assert_eq!(short(date(2026, 2, 19), Calendar::Islamic), "2");
    }

    #[test]
    fn a_day_that_nobody_has_settled_has_no_name() {
        let words = Words::with(Language::from_locale("en_US.UTF-8"), &[]);
        for calendar in [Calendar::Chinese, Calendar::Thai, Calendar::Islamic] {
            assert_eq!(words.beside(date(1990, 1, 1), calendar), None);
            assert_eq!(words.beside(date(2090, 1, 1), calendar), None);
            assert_eq!(words.beside(jiff::civil::Date::MIN, calendar), None);
            assert_eq!(words.beside(jiff::civil::Date::MAX, calendar), None);
        }
    }
}
