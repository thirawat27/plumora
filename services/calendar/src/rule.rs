//! How an event comes again: the `RRULE` of RFC 5545, as far as people use it.

use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, Unit};
use plumora_link::Repeat;

use crate::times::{Moment, Zones, weekday};

/// A rule that finds no day for so many periods never finds one, such as each 30 February.
const EMPTY: u32 = 2000;
/// An event has no more times than this. A rule can have been made to keep a computer busy.
const MOST: u32 = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, PartialEq)]
enum End {
    Never,
    After(u32),
    /// No later than this.
    Until(Moment),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    every: Every,
    interval: u32,
    end: End,
    /// With the number in the month or the year, such as -1 for the last one, or 0 for all.
    days: Vec<(i16, Weekday)>,
    month_days: Vec<i8>,
    months: Vec<i8>,
    places: Vec<i16>,
    week_begins: Weekday,
}

impl Rule {
    /// Nothing for one that says more than we understand. Its event is shown once, and its line stays as it is.
    pub fn read(text: &str, zones: &Zones) -> Option<Self> {
        let mut rule = Self {
            every: Every::Day,
            interval: 1,
            end: End::Never,
            days: Vec::new(),
            month_days: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
            week_begins: Weekday::Monday,
        };
        let mut every = None;
        for part in text.trim().trim_end_matches(';').split(';') {
            let (name, value) = part.split_once('=')?;
            let value = value.trim().to_ascii_uppercase();
            match name.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    every = Some(match value.as_str() {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        _ => return None,
                    });
                }
                "INTERVAL" => rule.interval = value.parse().ok().filter(|number| (1..=10_000).contains(number))?,
                "COUNT" => rule.end = End::After(value.parse().ok()?),
                "UNTIL" => rule.end = End::Until(Moment::read_value(&value, None, zones)?),
                "WKST" => rule.week_begins = weekday(&value)?,
                "BYDAY" => {
                    rule.days = list(&value, |day| {
                        let (number, day) = day.split_at_checked(day.len().checked_sub(2)?)?;
                        let number = if number.is_empty() { 0 } else { number.trim_start_matches('+').parse().ok()? };
                        Some((number, weekday(day)?))
                    })?
                }
                "BYMONTHDAY" => {
                    rule.month_days = list(&value, number)?;
                    rule.month_days.retain(|day| (-31..=31).contains(day) && *day != 0);
                }
                "BYMONTH" => {
                    rule.months = list(&value, number)?;
                    rule.months.retain(|month| (1..=12).contains(month));
                }
                "BYSETPOS" => rule.places = list(&value, number)?,
                name if name.starts_with("X-") => {}
                _ => return None,
            }
        }
        rule.every = every?;
        Some(rule)
    }

    /// What somebody can choose, or [`Repeat::Other`].
    pub fn repeat(&self, start: &Moment) -> Repeat {
        let begins = start.civil();
        let is_plain = self.interval == 1 && self.end == End::Never && self.places.is_empty();
        let is_its_month = self.months.is_empty() || self.every == Every::Year && self.months == [begins.month()];
        let is_its_day = self.month_days.is_empty() || self.month_days == [begins.day()];
        let mut days: Vec<_> = self.days.clone();
        days.sort_by_key(|(_, day)| day.to_monday_zero_offset());
        let is_own_week = days.is_empty() || days == [(0, begins.weekday())];
        let is_workdays =
            days.iter().map(|(number, day)| (*number, day.to_monday_zero_offset())).eq((0..5).map(|day| (0, day)));
        if !is_plain || !is_its_month {
            return Repeat::Other;
        }
        match self.every {
            Every::Day if days.is_empty() && self.month_days.is_empty() => Repeat::Daily,
            Every::Day | Every::Week if is_workdays && self.month_days.is_empty() => Repeat::Workdays,
            Every::Week if is_own_week && self.month_days.is_empty() => Repeat::Weekly,
            Every::Month if days.is_empty() && is_its_day => Repeat::Monthly,
            Every::Year if days.is_empty() && is_its_day => Repeat::Yearly,
            _ => Repeat::Other,
        }
    }

    /// The line for something that somebody has chosen.
    pub fn written(repeat: Repeat) -> Option<&'static str> {
        Some(match repeat {
            Repeat::Never | Repeat::Other => return None,
            Repeat::Daily => "FREQ=DAILY",
            Repeat::Workdays => "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR",
            Repeat::Weekly => "FREQ=WEEKLY",
            Repeat::Monthly => "FREQ=MONTHLY",
            Repeat::Yearly => "FREQ=YEARLY",
        })
    }

    /// Calls `each` with the days of the event by its own clock, in their order, until that says that it is enough. Those
    /// before `from` can be left out. The first one is always the event itself.
    pub fn each(&self, start: &Moment, from: DateTime, here: &TimeZone, mut each: impl FnMut(DateTime) -> bool) {
        let begins = start.civil();
        // To count them, all have to be found.
        let skipped =
            if matches!(self.end, End::After(_)) { 0 } else { self.periods_before(begins.date(), from.date()) };
        let (mut left, mut empty) = (if let End::After(count) = self.end { count.clamp(1, MOST) } else { MOST }, 0);
        let last = match &self.end {
            End::Until(until) if until.is_day() => Some((Some(until.civil().date()), None)),
            End::Until(until) => Some((None, until.instant(&zone_of(start, here)))),
            _ => None,
        };
        let is_over = |day: DateTime| match last {
            Some((Some(date), _)) => day.date() > date,
            Some((_, Some(time))) => start.at(day).instant(here).is_none_or(|day: Timestamp| day > time),
            _ => false,
        };
        if skipped == 0 {
            left -= 1;
            if !each(begins) {
                return;
            }
        }
        for period in skipped.. {
            let Some(dates) = self.dates(begins.date(), period) else { return };
            let mut has_any = false;
            for day in dates.into_iter().map(|date| date.to_datetime(begins.time())).filter(|day| *day > begins) {
                has_any = true;
                if left == 0 || is_over(day) || !each(day) {
                    return;
                }
                left -= 1;
            }
            empty = if has_any { 0 } else { empty + 1 };
            if empty > EMPTY {
                return;
            }
        }
    }

    /// So many periods lie wholly before `from`.
    fn periods_before(&self, begins: Date, from: Date) -> u32 {
        let unit = match self.every {
            Every::Day | Every::Week => Unit::Day,
            Every::Month | Every::Year => Unit::Month,
        };
        let Ok(span) = begins.until((unit, from)) else { return 0 };
        let whole = match self.every {
            Every::Day => span.get_days(),
            Every::Week => span.get_days() / 7,
            Every::Month => span.get_months(),
            Every::Year => span.get_months() / 12,
        };
        // The one before can still reach into it.
        (u32::try_from(whole).unwrap_or(0) / self.interval).saturating_sub(2)
    }

    /// The days of a period, in their order. Nothing when no calendar goes so far.
    fn dates(&self, begins: Date, period: u32) -> Option<Vec<Date>> {
        let count = i64::from(period) * i64::from(self.interval);
        let mut dates = match self.every {
            Every::Day => {
                let day = begins.checked_add(count.days()).ok()?;
                let is_right = self.is_month(day) && self.is_month_day(day) && self.is_day(day);
                if is_right { vec![day] } else { Vec::new() }
            }
            Every::Week => {
                let before = begins.weekday().since(self.week_begins);
                let first = begins.checked_sub(i64::from(before).days()).ok()?.checked_add(count.weeks()).ok()?;
                let is_right = |day: &Date| {
                    let is_day =
                        if self.days.is_empty() { day.weekday() == begins.weekday() } else { self.is_day(*day) };
                    is_day && self.is_month(*day)
                };
                (0..7).filter_map(|day: i64| first.checked_add(day.days()).ok()).filter(is_right).collect()
            }
            Every::Month => {
                let first = begins.first_of_month().checked_add(count.months()).ok()?;
                if self.is_month(first) { self.in_month(first, begins.day()) } else { Vec::new() }
            }
            Every::Year => {
                let first = Date::new(i16::try_from(i64::from(begins.year()) + count).ok()?, 1, 1).ok()?;
                self.in_year(first, begins)
            }
        };
        dates.sort();
        dates.dedup();
        if !self.places.is_empty() {
            let count = dates.len();
            let place = |place: &i16| match *place {
                0 => None,
                place @ 1.. => Some(usize::from(place.unsigned_abs()) - 1),
                place => count.checked_sub(usize::from(place.unsigned_abs())),
            };
            let places: Vec<usize> = self.places.iter().filter_map(place).collect();
            dates = dates.into_iter().enumerate().filter(|(at, _)| places.contains(at)).map(|(_, date)| date).collect();
        }
        Some(dates)
    }

    fn in_month(&self, first: Date, day: i8) -> Vec<Date> {
        let all = (1..=first.days_in_month()).filter_map(|day| Date::new(first.year(), first.month(), day).ok());
        if self.days.is_empty() && self.month_days.is_empty() {
            return all.filter(|date| date.day() == day).collect();
        }
        let long = i16::from(first.days_in_month());
        let is_right = |date: &Date| self.is_month_day(*date) && self.is_nth(*date, i16::from(date.day()), long);
        all.filter(is_right).collect()
    }

    fn in_year(&self, first: Date, begins: Date) -> Vec<Date> {
        let is_by_days = !self.days.is_empty() || !self.month_days.is_empty();
        if self.months.is_empty() && !self.days.is_empty() && self.month_days.is_empty() {
            // Their numbers count in the whole year.
            let long = first.days_in_year();
            let all = (0..i64::from(long)).filter_map(|day| first.checked_add(day.days()).ok());
            return all.filter(|date| self.is_nth(*date, date.day_of_year(), long)).collect();
        }
        let months: Vec<i8> = match (self.months.is_empty(), is_by_days) {
            (false, _) => self.months.clone(),
            (true, true) => (1..=12).collect(),
            (true, false) => vec![begins.month()],
        };
        let months = months.into_iter().filter_map(|month| Date::new(first.year(), month, 1).ok());
        months.flat_map(|month| self.in_month(month, begins.day())).collect()
    }

    fn is_month(&self, date: Date) -> bool {
        self.months.is_empty() || self.months.contains(&date.month())
    }

    fn is_month_day(&self, date: Date) -> bool {
        let from_end = date.day() - date.days_in_month() - 1;
        self.month_days.is_empty() || self.month_days.contains(&date.day()) || self.month_days.contains(&from_end)
    }

    fn is_day(&self, date: Date) -> bool {
        self.days.is_empty() || self.days.iter().any(|(_, day)| *day == date.weekday())
    }

    /// `place` is that of the day in something with so many days.
    fn is_nth(&self, date: Date, place: i16, long: i16) -> bool {
        let (from_start, from_end) = ((place - 1) / 7 + 1, -((long - place) / 7 + 1));
        let is_it = |(number, day): &(i16, Weekday)| {
            *day == date.weekday() && (*number == 0 || *number == from_start || *number == from_end)
        };
        self.days.is_empty() || self.days.iter().any(is_it)
    }
}

/// An end without a zone is told by the clock of the event.
fn zone_of(start: &Moment, here: &TimeZone) -> TimeZone {
    if let Moment::Zoned(_, _, zone) = start { zone.clone() } else { here.clone() }
}

fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.trim_start_matches('+').parse().ok()
}

fn list<T>(value: &str, read: impl Fn(&str) -> Option<T>) -> Option<Vec<T>> {
    value.split(',').map(|one| read(one.trim())).collect()
}

#[cfg(test)]
mod tests {
    use jiff::civil::DateTime;
    use jiff::tz::TimeZone;
    use plumora_link::Repeat;

    use super::Rule;
    use crate::times::{Moment, Zones};

    fn zoned(start: &str, zone: &str) -> Moment {
        Moment::Zoned(start.parse().unwrap(), zone.into(), TimeZone::get(zone).unwrap())
    }

    /// The first ones from this time on.
    fn days(rule: &str, start: &Moment, from: &str, most: usize) -> Vec<String> {
        let (mut all, from): (Vec<DateTime>, DateTime) = (Vec::new(), from.parse().unwrap());
        Rule::read(rule, &Zones::default()).unwrap().each(start, from, &TimeZone::UTC, |day| {
            all.extend((day >= from).then_some(day));
            all.len() < most
        });
        all.into_iter().map(|day| day.strftime("%y%m%d").to_string()).collect()
    }

    fn first(rule: &str, start: &str, most: usize) -> String {
        days(rule, &zoned(start, "America/New_York"), start, most).join(" ")
    }

    #[test]
    fn the_examples_of_the_rfc() {
        let start = "1997-09-02T09:00";
        let first = |rule, most| first(rule, start, most);
        assert_eq!(first("FREQ=DAILY;COUNT=3", 9), "970902 970903 970904");
        assert_eq!(first("FREQ=DAILY;UNTIL=19970905T000000Z", 9), "970902 970903 970904");
        assert_eq!(first("FREQ=DAILY;INTERVAL=10;COUNT=5", 9), "970902 970912 970922 971002 971012");
        assert_eq!(first("FREQ=WEEKLY;INTERVAL=2;WKST=SU", 3), "970902 970916 970930");
        assert_eq!(first("FREQ=WEEKLY;COUNT=4;WKST=SU;BYDAY=TU,TH", 9), "970902 970904 970909 970911");
        assert_eq!(first("FREQ=MONTHLY;BYMONTHDAY=2,15", 4), "970902 970915 971002 971015");
        assert_eq!(first("FREQ=MONTHLY;BYMONTHDAY=-3", 3), "970902 970928 971029");
        assert_eq!(first("FREQ=MONTHLY;BYDAY=TU;INTERVAL=2", 6), "970902 970909 970916 970923 970930 971104");
        assert_eq!(first("FREQ=MONTHLY;BYDAY=TU,WE,TH;BYSETPOS=3;COUNT=3", 9), "970902 970904 971007");
        assert_eq!(first("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-2", 3), "970902 970929 971030");
        assert_eq!(
            first("FREQ=YEARLY;INTERVAL=4;BYMONTH=11;BYDAY=TU;BYMONTHDAY=2,3,4,5,6,7,8", 3),
            "970902 971104 011106"
        );
        assert_eq!(first("FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13", 4), "970902 980213 980313 981113");
        assert_eq!(first("FREQ=YEARLY;BYDAY=20MO", 3), "970902 980518 990517");
        assert_eq!(first("FREQ=YEARLY;BYMONTH=3;BYDAY=2SU,-1SU", 3), "970902 980308 980329");
        assert_eq!(first("FREQ=DAILY;BYMONTH=1", 3), "970902 980101 980102");
        // The week begins on another day, and so other weeks are left out.
        let first = |rule| self::first(rule, "1997-08-05T09:00", 9);
        assert_eq!(first("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO"), "970805 970810 970819 970824");
        assert_eq!(first("FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU"), "970805 970817 970819 970831");
    }

    #[test]
    fn a_day_that_a_month_does_not_have_is_left_out() {
        assert_eq!(first("FREQ=MONTHLY", "2027-01-31T10:00", 4), "270131 270331 270531 270731");
        assert_eq!(first("FREQ=YEARLY", "2024-02-29T10:00", 3), "240229 280229 320229");
        // This day never comes, and it still ends.
        assert_eq!(first("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "2027-01-01T10:00", 3), "270101");
    }

    #[test]
    fn a_meeting_stays_at_its_hour_when_the_clocks_change() {
        let zone = TimeZone::get("Europe/Berlin").unwrap();
        let start = zoned("2027-03-26T09:00", "Europe/Berlin");
        let mut all = Vec::new();
        Rule::read("FREQ=DAILY;UNTIL=20270329T070000Z", &Zones::default()).unwrap().each(
            &start,
            start.civil(),
            &TimeZone::UTC,
            |day| {
                all.push(start.at(day).instant(&zone).unwrap().to_string());
                true
            },
        );
        // The last one is exactly at the end, one hour earlier for the rest of the world.
        assert_eq!(
            all,
            ["2027-03-26T08:00:00Z", "2027-03-27T08:00:00Z", "2027-03-28T07:00:00Z", "2027-03-29T07:00:00Z"]
        );
        // 2:30 does not exist on that day, and it is an hour later. The next day it is as before.
        let night = zoned("2027-03-27T02:30", "Europe/Berlin");
        let at = |day: &str| night.at(day.parse().unwrap()).instant(&zone).unwrap().to_string();
        assert_eq!(at("2027-03-28T02:30"), "2027-03-28T01:30:00Z");
        assert_eq!(at("2027-03-29T02:30"), "2027-03-29T00:30:00Z");
        // And in the autumn it is the first one of two.
        assert_eq!(at("2027-10-31T02:30"), "2027-10-31T00:30:00Z");
    }

    #[test]
    fn an_old_event_does_not_begin_again_from_its_first_day() {
        for rule in ["FREQ=DAILY", "FREQ=WEEKLY;INTERVAL=3;BYDAY=MO,FR", "FREQ=MONTHLY;INTERVAL=5", "FREQ=YEARLY"] {
            let start = zoned("1971-05-14T09:00", "Asia/Bangkok");
            let fast = days(rule, &start, "2027-01-01T00:00", 5);
            let counted = days(&format!("{rule};COUNT=199999"), &start, "2027-01-01T00:00", 5);
            assert_eq!(fast, counted, "{rule}");
            assert_eq!(fast.len(), 5);
        }
    }

    #[test]
    fn what_people_choose_is_known_again() {
        let start = zoned("2027-01-08T09:00", "Asia/Bangkok");
        let of = |rule| Rule::read(rule, &Zones::default()).map(|rule| rule.repeat(&start));
        for repeat in [Repeat::Daily, Repeat::Workdays, Repeat::Weekly, Repeat::Monthly, Repeat::Yearly] {
            assert_eq!(of(Rule::written(repeat).unwrap()), Some(repeat));
        }
        assert_eq!(of("FREQ=WEEKLY;BYDAY=FR;WKST=SU"), Some(Repeat::Weekly));
        assert_eq!(of("FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=8"), Some(Repeat::Yearly));
        for other in ["FREQ=DAILY;COUNT=3", "FREQ=WEEKLY;INTERVAL=2", "FREQ=WEEKLY;BYDAY=MO", "FREQ=MONTHLY;BYDAY=2FR"]
        {
            assert_eq!(of(other), Some(Repeat::Other), "{other}");
        }
        for wrong in [
            "",
            "DAILY",
            "FREQ=HOURLY",
            "FREQ=DAILY;BYHOUR=9",
            "INTERVAL=2",
            "FREQ=DAILY;INTERVAL=0",
            "FREQ=WEEKLY;BYDAY=XX",
        ] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }
}
