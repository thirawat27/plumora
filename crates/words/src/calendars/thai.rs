//! The Thai calendar of the moon, with the holy days of the Buddhists.
//!
//! A usual year has 354 days. Some have a second eighth month, and some another day at the end of the seventh. The
//! old rules for that do not agree with each other, and in 2016 the published year did not follow them either. So these
//! are only the years that are settled. Whoever adds one compares its three feasts with the published ones.

use jiff::civil::{Date, date};

use super::moon::{days_since, long};

/// The feasts on which nobody works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feast {
    Makha,
    Visakha,
    Asalha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub month: i32,
    /// Of two months with the number eight.
    pub is_second: bool,
    /// The moon grows for fifteen days, and they are counted anew when it becomes smaller.
    pub is_waning: bool,
    pub day: i32,
    /// At a half, full or new moon.
    pub is_holy: bool,
    pub feast: Option<Feast>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Year {
    Usual,
    /// The seventh month has 30 days.
    Day,
    /// There are two eighth months.
    Month,
}

/// The first month of the year 2000 begins before the winter does.
const FIRST: Date = date(1999, 12, 8);

/// From 2000 to 2028.
const YEARS: [Year; 29] = {
    use Year::{Day as D, Month as M, Usual as U};
    [D, U, M, U, M, D, U, M, U, D, M, U, M, U, U, M, D, U, M, U, D, M, U, M, U, D, M, U, U]
};

pub fn day(date: Date) -> Option<Day> {
    let mut rest = days_since(FIRST, date)?;
    for year in YEARS {
        for month in 1..=12 {
            let is_twice = year == Year::Month && month == 8;
            let days = long(month % 2 == 0 || (year == Year::Day && month == 7));
            for is_second in [false, true].into_iter().take(1 + usize::from(is_twice)) {
                if rest < days {
                    return Some(told(year, (month, is_second), rest + 1, days));
                }
                rest -= days;
            }
        }
    }
    None
}

fn told(year: Year, (month, is_second): (i32, bool), day: i32, days: i32) -> Day {
    // With two eighth months all feasts are a month later.
    let (makha, visakha) = if year == Year::Month { (4, 7) } else { (3, 6) };
    let feast = match month {
        _ if day != 15 => None,
        8 if is_second == (year == Year::Month) => Some(Feast::Asalha),
        _ if month == makha => Some(Feast::Makha),
        _ if month == visakha => Some(Feast::Visakha),
        _ => None,
    };
    Day {
        month,
        is_second,
        is_waning: day > 15,
        day: if day > 15 { day - 15 } else { day },
        is_holy: [8, 15, 23, days].contains(&day),
        feast,
    }
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::civil::{Date, date};

    use super::{FIRST, Feast, day};

    /// The days on which nobody had to work, or the one before them if that was moved.
    const KNOWN: [(i16, [(i8, i8); 3]); 20] = [
        (2000, [(2, 19), (5, 17), (7, 16)]),
        (2009, [(2, 9), (5, 8), (7, 7)]),
        (2010, [(2, 28), (5, 28), (7, 26)]),
        (2011, [(2, 18), (5, 17), (7, 15)]),
        (2012, [(3, 7), (6, 4), (8, 2)]),
        (2013, [(2, 25), (5, 24), (7, 22)]),
        (2014, [(2, 14), (5, 13), (7, 11)]),
        (2015, [(3, 4), (6, 1), (7, 30)]),
        (2016, [(2, 22), (5, 20), (7, 19)]),
        (2017, [(2, 11), (5, 10), (7, 8)]),
        (2018, [(3, 1), (5, 29), (7, 27)]),
        (2019, [(2, 19), (5, 18), (7, 16)]),
        (2020, [(2, 8), (5, 6), (7, 5)]),
        (2021, [(2, 26), (5, 26), (7, 24)]),
        (2022, [(2, 16), (5, 15), (7, 13)]),
        (2023, [(3, 6), (6, 3), (8, 1)]),
        (2024, [(2, 24), (5, 22), (7, 20)]),
        (2025, [(2, 12), (5, 11), (7, 10)]),
        (2026, [(3, 3), (5, 31), (7, 29)]),
        (2027, [(2, 21), (5, 20), (7, 18)]),
    ];

    #[test]
    fn the_feasts_are_where_they_were() {
        for (year, feasts) in KNOWN {
            let found: Vec<(Date, Feast)> = date(year, 1, 1)
                .series(1.day())
                .take_while(|day| day.year() == year)
                .filter_map(|at| Some((at, day(at)?.feast?)))
                .collect();
            let known = feasts.iter().zip([Feast::Makha, Feast::Visakha, Feast::Asalha]);
            let known: Vec<_> = known.map(|(&(month, day), feast)| (date(year, month, day), feast)).collect();
            assert_eq!(found, known);
        }
    }

    #[test]
    fn a_holy_day_comes_every_seven_or_eight_days() {
        let holy: Vec<Date> =
            FIRST.series(1.day()).take(366 * 30).filter(|at| day(*at).is_some_and(|it| it.is_holy)).collect();
        assert_eq!(holy.len(), 4 * (29 * 12 + 10));
        for pair in holy.windows(2) {
            let days = pair[1].duration_since(pair[0]).as_hours() / 24;
            assert!((6..=8).contains(&days), "{pair:?}");
        }
    }

    #[test]
    fn what_is_not_settled_has_no_day() {
        assert_eq!(day(date(1999, 12, 7)), None);
        assert!(day(date(2028, 11, 15)).is_some());
        assert_eq!(day(date(2028, 12, 1)), None);
    }
}
