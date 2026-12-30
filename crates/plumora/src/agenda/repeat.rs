//! On which days something repeats itself, by the rules of RFC 5545. All times are those on the clock of its
//! own zone.

use super::{DAY, day_of};
use crate::shell::Now;

/// So many steps are taken for one appointment at most. That is a day in each of fifty years.
const MOST_STEPS: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    every: Every,
    interval: i64,
    count: Option<usize>,
    /// The last moment, and whether it is on the clock of Greenwich.
    pub until: Option<(i64, bool)>,
    /// The day from Monday, and which one of the month or the year, counted from its end if that is below 0.
    /// 0 is each of them.
    weekdays: Vec<(i64, i64)>,
    month_days: Vec<i64>,
    months: Vec<u32>,
    places: Vec<i64>,
    week_start: i64,
}

const WEEKDAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

impl Rule {
    /// `FREQ=MONTHLY;BYDAY=-1FR`. A rule that says more than can be followed here is none: the first time is
    /// right, and a wrong one would be worse than none.
    pub fn read(text: &str) -> Option<Self> {
        let mut rule = Self {
            every: Every::Day,
            interval: 1,
            count: None,
            until: None,
            weekdays: Vec::new(),
            month_days: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
            week_start: 0,
        };
        let weekday = |name: &str| WEEKDAYS.iter().position(|known| *known == name).map(|day| day as i64);
        let mut has_every = false;
        for part in text.split(';').filter(|part| !part.trim().is_empty()) {
            let (name, value) = part.split_once('=')?;
            let value = value.trim().to_ascii_uppercase();
            let numbers = |most: i64| -> Option<Vec<i64>> {
                let number = |text: &str| {
                    text.trim().parse().ok().filter(|number: &i64| (1..=most).contains(&number.abs()))
                };
                value.split(',').take(400).map(number).collect()
            };
            match &name.trim().to_ascii_uppercase()[..] {
                "FREQ" => {
                    has_every = true;
                    rule.every = match &value[..] {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        _ => return None,
                    }
                }
                "INTERVAL" => {
                    rule.interval = value.parse().ok().filter(|times| (1..=10_000).contains(times))?
                }
                "COUNT" => rule.count = Some(value.parse().ok()?),
                "UNTIL" => rule.until = Some(super::ics::until(&value)?),
                "BYDAY" => {
                    for day in value.split(',').take(400) {
                        let (which, name) = day.trim().split_at_checked(day.trim().len().checked_sub(2)?)?;
                        let which = if which.is_empty() { 0 } else { which.parse().ok()? };
                        rule.weekdays.push((which, weekday(name)?));
                    }
                }
                "BYMONTHDAY" => rule.month_days = numbers(31)?,
                "BYMONTH" => {
                    rule.months = numbers(12)?.into_iter().map(|month| month.unsigned_abs() as u32).collect()
                }
                "BYSETPOS" => rule.places = numbers(366)?,
                "WKST" => rule.week_start = weekday(&value)?,
                _ => return None,
            }
        }
        // Whatever comes again and again is the same day, and would only be looked for once more.
        rule.weekdays.sort_unstable();
        rule.weekdays.dedup();
        rule.months.sort_unstable();
        rule.months.dedup();
        for numbers in [&mut rule.month_days, &mut rule.places] {
            numbers.sort_unstable();
            numbers.dedup();
        }
        has_every.then_some(rule)
    }

    /// The starts between two moments, of something that starts for the first time at `first`.
    pub fn starts(&self, first: i64, from: i64, to: i64) -> Vec<i64> {
        let (first_day, time) = (first.div_euclid(DAY), first.rem_euclid(DAY));
        // An end in Greenwich can be up to a day later on the clock here. Whoever asks knows both clocks, and takes
        // away what is too much.
        let last =
            |(until, is_greenwich): (i64, bool)| until.saturating_add(if is_greenwich { DAY } else { 1 });
        let last = self.until.map_or(to, |until| last(until).min(to));
        let mut found = Vec::new();
        let mut count = 0;
        // Whoever counts has to begin at the start.
        let ahead = if self.count.is_some() { 0 } else { self.steps_before(first_day, from.div_euclid(DAY)) };
        // The first one is a part of it, whether it follows the rule or not.
        if first >= from && first < last && self.count != Some(0) {
            found.push(first);
        }
        if !self.days(first_day, 0).contains(&first_day) {
            count += 1;
        }
        for step in ahead..ahead + MOST_STEPS as i64 {
            let begin = self.begin(first_day, step);
            if begin * DAY >= last {
                break;
            }
            for day in self.days(first_day, step) {
                let start = day * DAY + time;
                if start < first {
                    continue;
                }
                count += 1;
                if start >= last || self.count.is_some_and(|most| count > most) {
                    return found;
                }
                if start > first && start >= from {
                    found.push(start);
                }
            }
        }
        found
    }

    /// How many steps lie so far back that they cannot matter.
    fn steps_before(&self, first: i64, from: i64) -> i64 {
        let days = match self.every {
            Every::Day => 1,
            Every::Week => 7,
            Every::Month => 31,
            Every::Year => 366,
        };
        ((from - first) / (days * self.interval) - 2).max(0)
    }

    /// The month so many steps after the first one, and its year.
    fn month(&self, first: i64, step: i64) -> (i64, u32) {
        let now = Now::at(first * DAY);
        let months = now.year * 12 + i64::from(now.month) - 1 + step * self.interval;
        (months.div_euclid(12), months.rem_euclid(12) as u32 + 1)
    }

    /// The first day of a step.
    fn begin(&self, first: i64, step: i64) -> i64 {
        match self.every {
            Every::Day => first + step * self.interval,
            Every::Week => {
                let ahead = (Now::at(first * DAY).weekday() as i64 - self.week_start).rem_euclid(7);
                first - ahead + 7 * step * self.interval
            }
            Every::Month => {
                let (year, month) = self.month(first, step);
                day_of(year, month, 1)
            }
            Every::Year => day_of(Now::at(first * DAY).year + step * self.interval, 1, 1),
        }
    }

    /// The days of a step, in their order.
    fn days(&self, first: i64, step: i64) -> Vec<i64> {
        let begin = self.begin(first, step);
        let start = Now::at(first * DAY);
        let is_month = |day: &i64| self.months.is_empty() || self.months.contains(&Now::at(day * DAY).month);
        let weekday = |day: i64| Now::at(day * DAY).weekday() as i64;
        let has_weekday = |day: &i64| {
            self.weekdays.is_empty() || self.weekdays.iter().any(|(_, name)| *name == weekday(*day))
        };
        let mut days: Vec<i64> = match self.every {
            Every::Day => {
                let in_month = |day: &i64| self.month_days.is_empty() || self.is_month_day(*day);
                [begin].into_iter().filter(|day| in_month(day) && has_weekday(day)).collect()
            }
            Every::Week if self.weekdays.is_empty() => {
                vec![begin + (start.weekday() as i64 - self.week_start).rem_euclid(7)]
            }
            Every::Week => (begin..begin + 7).filter(has_weekday).collect(),
            Every::Month => {
                let (year, month) = self.month(first, step);
                self.days_of_month(year, month, start.day.into())
            }
            Every::Year => {
                let year = Now::at(begin * DAY).year;
                if self.months.is_empty() && self.month_days.is_empty() && !self.weekdays.is_empty() {
                    self.weekdays_in(day_of(year, 1, 1), day_of(year + 1, 1, 1))
                } else {
                    let months: Vec<u32> = match (self.months.is_empty(), self.month_days.is_empty()) {
                        (false, _) => self.months.clone(),
                        (true, false) => (1..=12).collect(),
                        (true, true) => vec![start.month],
                    };
                    let days = |month: &u32| self.days_of_month(year, *month, start.day.into());
                    months.iter().flat_map(days).collect()
                }
            }
        };
        days.retain(is_month);
        days.sort_unstable();
        days.dedup();
        if self.places.is_empty() {
            return days;
        }
        let at = |place: &i64| {
            let place = if *place < 0 { days.len() as i64 + place } else { place - 1 };
            usize::try_from(place).ok().and_then(|place| days.get(place).copied())
        };
        let mut chosen: Vec<i64> = self.places.iter().filter_map(at).collect();
        chosen.sort_unstable();
        chosen.dedup();
        chosen
    }

    fn is_month_day(&self, day: i64) -> bool {
        let now = Now::at(day * DAY);
        let (year, month) = if now.month == 12 { (now.year + 1, 1) } else { (now.year, now.month + 1) };
        let from_end = day - day_of(year, month, 1);
        self.month_days.iter().any(|wanted| *wanted == i64::from(now.day) || *wanted == from_end)
    }

    /// `usual` is the day of the month of the first time, for a rule that names none.
    fn days_of_month(&self, year: i64, month: u32, usual: i64) -> Vec<i64> {
        let begin = day_of(year, month, 1);
        let end = if month == 12 { day_of(year + 1, 1, 1) } else { day_of(year, month + 1, 1) };
        if self.month_days.is_empty() {
            if self.weekdays.is_empty() {
                // A month that is too short has none.
                return Some(begin + usual - 1).filter(|day| *day < end).into_iter().collect();
            }
            return self.weekdays_in(begin, end);
        }
        let is_wanted = |day: &i64| {
            let weekday = Now::at(day * DAY).weekday() as i64;
            self.is_month_day(*day)
                && (self.weekdays.is_empty() || self.weekdays.iter().any(|(_, name)| *name == weekday))
        };
        (begin..end).filter(is_wanted).collect()
    }

    /// The weekdays of the rule in a month or a year.
    fn weekdays_in(&self, begin: i64, end: i64) -> Vec<i64> {
        let mut days = Vec::new();
        let start = Now::at(begin * DAY).weekday() as i64;
        for (which, name) in &self.weekdays {
            let first = begin + (name - start).rem_euclid(7);
            match *which {
                0 => days.extend((first..end).step_by(7)),
                which => {
                    let count = (end - first + 6).div_euclid(7);
                    let place = if which < 0 { count + which } else { which - 1 };
                    days.extend((0..count).contains(&place).then_some(first + 7 * place));
                }
            }
        }
        days
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The days as month and day, of something that starts at nine o'clock.
    fn days(
        rule: &str,
        first: (i64, u32, i64),
        from: (i64, u32, i64),
        to: (i64, u32, i64),
    ) -> Vec<(u32, u32)> {
        let at = |(year, month, day): (i64, u32, i64)| day_of(year, month, day) * DAY;
        let starts = Rule::read(rule).unwrap().starts(at(first) + 9 * 3600, at(from), at(to));
        assert!(starts.iter().all(|start| start.rem_euclid(DAY) == 9 * 3600));
        starts.iter().map(|start| Now::at(*start)).map(|now| (now.month, now.day)).collect()
    }

    /// Most of these are examples of RFC 5545, in the year 1997.
    #[test]
    fn rules_are_followed() {
        let first = (1997, 9, 2);
        let (from, to) = ((1997, 9, 1), (1997, 11, 1));
        assert_eq!(days("FREQ=DAILY;COUNT=3", first, from, to), [(9, 2), (9, 3), (9, 4)]);
        assert_eq!(days("FREQ=DAILY;INTERVAL=10;COUNT=3", first, from, to), [(9, 2), (9, 12), (9, 22)]);
        assert_eq!(days("FREQ=WEEKLY;UNTIL=19970916T130000Z", first, from, to), [(9, 2), (9, 9), (9, 16)]);
        assert_eq!(
            days("FREQ=WEEKLY;INTERVAL=2;COUNT=5;WKST=SU;BYDAY=TU,TH", first, from, to),
            [(9, 2), (9, 4), (9, 16), (9, 18), (9, 30)]
        );
        // The day with which a week begins decides here.
        let five = (1997, 8, 5);
        let some = |start: &str| {
            days(&format!("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST={start}"), five, (1997, 8, 1), to)
        };
        assert_eq!(some("MO"), [(8, 5), (8, 10), (8, 19), (8, 24)]);
        assert_eq!(some("SU"), [(8, 5), (8, 17), (8, 19), (8, 31)]);
        assert_eq!(
            days("FREQ=MONTHLY;COUNT=3;BYDAY=1FR", (1997, 9, 5), from, (1998, 1, 1)),
            [(9, 5), (10, 3), (11, 7)]
        );
        assert_eq!(days("FREQ=MONTHLY;BYDAY=-2MO", (1997, 9, 22), from, to), [(9, 22), (10, 20)]);
        assert_eq!(days("FREQ=MONTHLY;BYMONTHDAY=-3", (1997, 9, 28), from, to), [(9, 28), (10, 29)]);
        assert_eq!(
            days("FREQ=MONTHLY;BYMONTHDAY=2,15", first, from, to),
            [(9, 2), (9, 15), (10, 2), (10, 15)]
        );
        // The first Saturday after the first Sunday, and the last day on which people work.
        assert_eq!(
            days("FREQ=MONTHLY;BYDAY=SA;BYMONTHDAY=7,8,9,10,11,12,13", (1997, 9, 13), from, to),
            [(9, 13), (10, 11)]
        );
        assert_eq!(
            days("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", (1997, 9, 30), from, to),
            [(9, 30), (10, 31)]
        );
        assert_eq!(days("FREQ=YEARLY;BYDAY=20MO", (1997, 5, 19), (1998, 1, 1), (1999, 1, 1)), [(5, 18)]);
        assert_eq!(
            days(
                "FREQ=YEARLY;INTERVAL=4;BYMONTH=11;BYDAY=TU;BYMONTHDAY=2,3,4,5,6,7,8",
                (1996, 11, 5),
                (2000, 1, 1),
                (2001, 1, 1)
            ),
            [(11, 7)]
        );
        // A birthday in a year without that day, and a month without the 31st.
        assert_eq!(days("FREQ=YEARLY", (2024, 2, 29), (2025, 1, 1), (2029, 1, 1)), [(2, 29)]);
        assert_eq!(
            days("FREQ=MONTHLY", (2026, 1, 31), (2026, 1, 1), (2026, 6, 1)),
            [(1, 31), (3, 31), (5, 31)]
        );
        // The first time counts, also when it does not follow the rule.
        assert_eq!(
            days("FREQ=WEEKLY;BYDAY=FR;COUNT=2", (2026, 12, 1), (2026, 12, 1), (2027, 1, 1)),
            [(12, 1), (12, 4)]
        );
    }

    #[test]
    fn years_later_it_is_still_the_right_day() {
        for rule in ["FREQ=DAILY", "FREQ=WEEKLY", "FREQ=MONTHLY;BYDAY=TU", "FREQ=YEARLY;BYDAY=TU"] {
            let found = days(rule, (1997, 9, 2), (2026, 12, 15), (2026, 12, 16));
            assert_eq!(found, [(12, 15)], "{rule}");
        }
        assert!(days("FREQ=WEEKLY;COUNT=400", (1997, 9, 2), (2026, 1, 1), (2027, 1, 1)).is_empty());
    }

    #[test]
    fn nobody_is_kept_busy() {
        let since = std::time::Instant::now();
        for rule in [
            "FREQ=DAILY;COUNT=99999999",
            "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=31",
            "FREQ=YEARLY;INTERVAL=10000;COUNT=9999999",
            "FREQ=MONTHLY;BYDAY=MO;BYSETPOS=300",
        ] {
            days(rule, (1, 1, 1), (2026, 1, 1), (2027, 1, 1));
        }
        assert!(since.elapsed().as_secs() < 20, "{:?}", since.elapsed());
        for odd in [
            "",
            "FREQ",
            "FREQ=SECONDLY",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=DAILY;INTERVAL=-1",
            "FREQ=DAILY;BYDAY=XX",
            "FREQ=DAILY;BYDAY=ก",
            "FREQ=DAILY;BYDAY=,",
            "FREQ=DAILY;COUNT=-1",
            "FREQ=DAILY;BYHOUR=3",
            "INTERVAL=2",
            "FREQ=DAILY;UNTIL=soon",
            "FREQ=MONTHLY;BYMONTHDAY=99",
            "FREQ=DAILY;BYMONTH=0",
        ] {
            assert_eq!(Rule::read(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_word_that_comes_again_and_again_counts_once() {
        let since = std::time::Instant::now();
        let many = |word: &str| vec![word; 400].join(",");
        let rule = format!("FREQ=YEARLY;COUNT=99999999;BYMONTH={};BYDAY={}", many("1"), many("MO"));
        let whole = days(&rule, (1, 1, 1), (2026, 1, 1), (2027, 1, 1));
        assert_eq!(whole, days("FREQ=YEARLY;BYMONTH=1;BYDAY=MO", (1, 1, 1), (2026, 1, 1), (2027, 1, 1)));
        // Every one of them is another one here.
        let each: Vec<String> = (1..=53).flat_map(|n| WEEKDAYS.map(|day| format!("{n}{day}"))).collect();
        let rule =
            format!("FREQ=YEARLY;COUNT=99999999;BYMONTH=1,2,3,4,5,6,7,8,9,10,11,12;BYDAY={}", each.join(","));
        assert_eq!(days(&rule, (1, 1, 1), (2026, 1, 1), (2027, 1, 1)).len(), 365);
        assert!(since.elapsed().as_secs() < 40, "{:?}", since.elapsed());
    }
}
