//! The Islamic calendar as Saudi Arabia has it, which is called Umm al-Qura. It follows the moon over Mecca, so these are
//! its published months and no formula. Where the moon has to be seen first, a month can begin a day later.

use jiff::civil::{Date, date};

use super::moon::{days_since, long};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

const FIRST: Date = date(1999, 4, 17);
const FIRST_YEAR: i32 = 1420;

/// The years from 1420 to 1474. The lowest bit says whether the first month is long.
const YEARS: [u16; 55] = [
    0xbd2, 0xbc4, 0xb89, 0xa95, 0x52d, 0x5ad, 0xb6a, 0x6d4, 0xdc9, 0xd92, 0xaa6, 0x956, 0x2ae, 0x56d, 0x36a, 0xb55,
    0xaaa, 0x94d, 0x49d, 0x95d, 0x2ba, 0x5b5, 0x5aa, 0xd55, 0xa9a, 0x92e, 0x26e, 0x55d, 0xada, 0x6d4, 0x6a5, 0xb27,
    0xa4d, 0x4ad, 0x56d, 0xb5a, 0x754, 0xf49, 0xe92, 0xd26, 0xa56, 0x356, 0x6b5, 0xbaa, 0xb92, 0xb25, 0x68b, 0xa9b,
    0x55a, 0xada, 0x5b4, 0xda9, 0xb52, 0xa9a, 0x536,
];

pub fn day(date: Date) -> Option<Day> {
    let mut rest = days_since(FIRST, date)?;
    for (year, months) in (FIRST_YEAR..).zip(YEARS) {
        for month in 1..=12 {
            let days = long(months >> (month - 1) & 1 == 1);
            if rest < days {
                return Some(Day { year, month, day: rest + 1 });
            }
            rest -= days;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{Day, day};

    #[test]
    fn its_months_begin_on_their_known_days() {
        let known = [
            ((2023, 3, 23), (1444, 9)),
            ((2023, 4, 21), (1444, 10)),
            ((2024, 3, 11), (1445, 9)),
            ((2024, 4, 10), (1445, 10)),
            ((2024, 7, 7), (1446, 1)),
            ((2025, 3, 1), (1446, 9)),
            ((2025, 3, 30), (1446, 10)),
            ((2025, 6, 26), (1447, 1)),
            ((2026, 2, 18), (1447, 9)),
            ((2026, 3, 20), (1447, 10)),
        ];
        for ((on, month_of_year, at), (year, month)) in known {
            assert_eq!(day(date(on, month_of_year, at)), Some(Day { year, month, day: 1 }), "{on}-{month_of_year}");
        }
        // The pilgrims are at Arafat, and after them comes the feast.
        assert_eq!(day(date(2025, 6, 6)), Some(Day { year: 1446, month: 12, day: 10 }));
    }

    #[test]
    fn it_ends_where_its_months_do() {
        assert_eq!(day(date(1999, 4, 16)), None);
        assert_eq!(day(date(2052, 8, 25)), Some(Day { year: 1474, month: 12, day: 29 }));
        assert_eq!(day(date(2052, 8, 26)), None);
    }
}
