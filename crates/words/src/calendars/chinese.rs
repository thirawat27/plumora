//! The Chinese calendar. Its months begin on the day of the new moon in Beijing. Some new moons are only minutes from
//! midnight, so these are the published months and no formula.

use jiff::civil::{Date, date};

use super::moon::{days_since, long};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub month: i32,
    /// Of two months with the same number.
    pub is_second: bool,
    pub day: i32,
}

/// The New Year of the first one.
const FIRST: Date = date(2000, 2, 5);

/// The years from 2000 to 2050. The last digit says which month is there twice, the three before it which of the twelve
/// months are long, and the first one whether the second of the two is.
const YEARS: [u32; 51] = [
    0x0c960, 0x0d954, 0x0d4a0, 0x0da50, 0x07552, 0x056a0, 0x0abb7, 0x025d0, 0x092d0, 0x0cab5, 0x0a950, 0x0b4a0,
    0x0baa4, 0x0ad50, 0x055d9, 0x04ba0, 0x0a5b0, 0x15176, 0x052b0, 0x0a930, 0x07954, 0x06aa0, 0x0ad50, 0x05b52,
    0x04b60, 0x0a6e6, 0x0a4e0, 0x0d260, 0x0ea65, 0x0d530, 0x05aa0, 0x076a3, 0x096d0, 0x04afb, 0x04ad0, 0x0a4d0,
    0x1d0b6, 0x0d250, 0x0d520, 0x0dd45, 0x0b5a0, 0x056d0, 0x055b2, 0x049b0, 0x0a577, 0x0a4b0, 0x0aa50, 0x1b255,
    0x06d20, 0x0ada0, 0x14b63,
];

pub fn day(date: Date) -> Option<Day> {
    let mut rest = days_since(FIRST, date)?;
    for year in YEARS {
        for month in 1..=12 {
            let is_long = year >> (16 - month) & 1 == 1;
            let second = (year & 0xf == month).then_some(year >> 16 & 1 == 1);
            for (is_second, is_long) in [(false, Some(is_long)), (true, second)] {
                let Some(days) = is_long.map(long) else { continue };
                if rest < days {
                    return Some(Day { month: month.cast_signed(), is_second, day: rest + 1 });
                }
                rest -= days;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::civil::date;

    use super::{Day, day};

    #[test]
    fn a_year_begins_on_its_known_day() {
        let known = [
            (2000, 2, 5),
            (2008, 2, 7),
            (2015, 2, 19),
            (2018, 2, 16),
            (2019, 2, 5),
            (2020, 1, 25),
            (2021, 2, 12),
            (2022, 2, 1),
            (2023, 1, 22),
            (2024, 2, 10),
            (2025, 1, 29),
            (2026, 2, 17),
            (2027, 2, 6),
            (2028, 1, 26),
            (2029, 2, 13),
            (2030, 2, 3),
            (2033, 1, 31),
            (2034, 2, 19),
            (2050, 1, 23),
        ];
        for (year, month, at) in known {
            let first = day(date(year, month, at)).unwrap();
            assert_eq!(first, Day { month: 1, is_second: false, day: 1 }, "{year}");
            let eve = day(date(year, month, at).checked_sub(1.day()).unwrap());
            assert!(year == 2000 || eve.is_some_and(|eve| eve.month == 12 && eve.day >= 29), "{year}");
        }
    }

    #[test]
    fn some_months_are_there_twice() {
        let second = |year, month, at| day(date(year, month, at)).unwrap();
        for (at, month) in [((2017, 7, 23), 6), ((2020, 5, 23), 4), ((2023, 3, 22), 2), ((2025, 7, 25), 6)] {
            assert_eq!(second(at.0, at.1, at.2), Day { month, is_second: true, day: 1 }, "{at:?}");
        }
        // That of 2033 is the last of the year that so many tables have wrong.
        assert_eq!(second(2033, 12, 22), Day { month: 11, is_second: true, day: 1 });
    }

    #[test]
    fn its_feasts_are_where_they_were() {
        // In the middle of the autumn, and with the dragon boats.
        assert_eq!(day(date(2025, 10, 6)), Some(Day { month: 8, is_second: false, day: 15 }));
        assert_eq!(day(date(2024, 9, 17)), Some(Day { month: 8, is_second: false, day: 15 }));
        assert_eq!(day(date(2024, 6, 10)), Some(Day { month: 5, is_second: false, day: 5 }));
        assert_eq!(day(date(2051, 2, 10)), Some(Day { month: 12, is_second: false, day: 29 }));
        assert_eq!(day(date(2051, 2, 11)), None);
    }
}
