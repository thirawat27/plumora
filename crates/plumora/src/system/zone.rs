//! What a file of a time zone says, as RFC 8536 describes it: when the clocks have changed, and by which rule they
//! go on. Some systems leave out every change that follows from the rule.

use crate::dates;
use std::path::Path;

const DAY: i64 = 86_400;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    /// From when on the clocks were how many seconds before Greenwich.
    changes: Vec<(i64, i64)>,
    before: i64,
    after: Option<Rule>,
}

/// The usual time, and the time of the summer from one change to another.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rule {
    usual: i64,
    summer: Option<(i64, Change, Change)>,
}

/// A change every year: the day, and the seconds after its midnight on the clock that ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Change {
    day: Day,
    time: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Day {
    /// The month, which of its weeks, of which 5 is the last one, and the day from Sunday.
    Week(u32, i64, i64),
    /// From 1, without the leap day.
    Julian(i64),
    /// From 0, with it.
    Counted(i64),
}

/// Days since 1970.
fn day_of(year: i64, month: u32, day: i64) -> i64 {
    dates::days(year, month, day) - dates::days(1970, 1, 1)
}

impl Day {
    fn in_year(self, year: i64) -> i64 {
        match self {
            Self::Week(month, week, weekday) => {
                let first = day_of(year, month, 1);
                // The first day of 1970 was a Thursday.
                let ahead = (weekday - (first + 4)).rem_euclid(7);
                let next = if month == 12 { day_of(year + 1, 1, 1) } else { day_of(year, month + 1, 1) };
                let day = first + ahead + 7 * (week - 1);
                if day >= next { day - 7 } else { day }
            }
            Self::Julian(day) => {
                let is_leap = day_of(year, 3, 1) - day_of(year, 2, 28) == 2;
                day_of(year, 1, 1) + day - 1 + i64::from(is_leap && day >= 60)
            }
            Self::Counted(day) => day_of(year, 1, 1) + day,
        }
    }
}

impl Rule {
    /// `CET-1CEST,M3.5.0,M10.5.0/3`
    fn read(text: &str) -> Option<Self> {
        let mut parts = text.split(',');
        let (usual, rest) = clock(parts.next()?)?;
        if rest.is_empty() {
            return Some(Self { usual, summer: None });
        }
        let (summer, rest) = if rest.contains(|c: char| c.is_ascii_digit()) && !rest.starts_with('<') {
            clock(rest)?
        } else {
            clock(rest).unwrap_or((usual + 3600, ""))
        };
        if !rest.is_empty() {
            return None;
        }
        let mut change = || {
            let (day, time) = parts.next().map(|part| part.split_once('/').unwrap_or((part, "2")))?;
            let number =
                |text: &str, most: i64| text.parse::<i64>().ok().filter(|number| (0..=most).contains(number));
            let day = if let Some(week) = day.strip_prefix('M') {
                let mut numbers = week.split('.');
                let month = number(numbers.next()?, 12).filter(|month| *month > 0)? as u32;
                let week = number(numbers.next()?, 5).filter(|week| *week > 0)?;
                Day::Week(month, week, number(numbers.next()?, 6)?)
            } else if let Some(day) = day.strip_prefix('J') {
                Day::Julian(number(day, 365)?)
            } else {
                Day::Counted(number(day, 365)?)
            };
            Some(Change { day, time: seconds(time)? })
        };
        Some(Self { usual, summer: Some((summer, change()?, change()?)) })
    }

    fn at(&self, time: i64) -> i64 {
        let Some((summer, begin, end)) = self.summer else { return self.usual };
        // The year of the usual clock; the changes are never near its end.
        let year = year_of(time + self.usual);
        let begin = begin.day.in_year(year) * DAY + begin.time - self.usual;
        let end = end.day.in_year(year) * DAY + end.time - summer;
        let is_summer =
            if begin < end { (begin..end).contains(&time) } else { !(end..begin).contains(&time) };
        if is_summer { summer } else { self.usual }
    }
}

fn year_of(time: i64) -> i64 {
    let day = time.div_euclid(DAY);
    let mut year = 1970 + day.div_euclid(366);
    while day_of(year + 1, 1, 1) <= day {
        year += 1;
    }
    year
}

/// The name of a clock and how far it is before Greenwich, and what comes after it. The file counts the
/// other way round.
fn clock(text: &str) -> Option<(i64, &str)> {
    let rest = if let Some(quoted) = text.strip_prefix('<') {
        quoted.split_once('>')?.1
    } else {
        text.trim_start_matches(|c: char| c.is_ascii_alphabetic())
    };
    let end = rest.find(|c: char| !(c.is_ascii_digit() || "+-:".contains(c))).unwrap_or(rest.len());
    let (number, rest) = rest.split_at(end);
    Some((-seconds(number)?, rest))
}

/// `-1`, `5:30` or `02:00:00`, in seconds.
fn seconds(text: &str) -> Option<i64> {
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let mut all = 0;
    for (index, part) in text.split(':').enumerate() {
        let part = part.parse::<i64>().ok().filter(|part| (0..=167).contains(part))?;
        all += part * *[3600, 60, 1].get(index)?;
    }
    Some(sign * all)
}

impl Zone {
    /// A zone of the system, by its name. It comes from files of others too, so it can only be a name.
    pub fn named(name: &str) -> Option<Self> {
        let is_name = |part: &str| {
            !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || b"_+-".contains(&c))
        };
        if name.len() > 60 || !name.split('/').all(is_name) {
            return None;
        }
        let path = Path::new("/usr/share/zoneinfo").join(name);
        path.metadata().ok().filter(|file| file.is_file() && file.len() < 1 << 20)?;
        Self::read(&std::fs::read(path).ok()?)
    }

    /// The one in which the computer is.
    pub fn here() -> Self {
        std::fs::read("/etc/localtime").ok().and_then(|file| Self::read(&file)).unwrap_or_default()
    }

    pub fn read(file: &[u8]) -> Option<Self> {
        const HEAD: usize = 44;
        let counts = |head: &[u8]| -> Option<[usize; 6]> {
            let head = head.get(..HEAD).filter(|head| head.starts_with(b"TZif"))?;
            Some(std::array::from_fn(|at| {
                let count = head[20 + 4 * at..24 + 4 * at].try_into().unwrap_or_default();
                // No file is that long. This way the sums below stay numbers.
                u32::from_be_bytes(count).min(1 << 20) as usize
            }))
        };
        // The first part has times of 32 bits, for programs of long ago; the second one has 64.
        let [utc, standard, leaps, times, kinds, letters] = counts(file)?;
        let data = file.get(HEAD + times * 5 + kinds * 6 + letters + leaps * 8 + standard + utc..)?;
        let [utc, standard, leaps, times, kinds, letters] = counts(data)?;
        let data = &data[HEAD..];
        let clock = |kind: usize| {
            let place = times * 9 + 6 * kind.min(kinds.checked_sub(1)?);
            Some(i64::from(i32::from_be_bytes(data.get(place..place + 4)?.try_into().ok()?)))
        };
        let change = |at: usize| {
            let time = i64::from_be_bytes(data.get(at * 8..at * 8 + 8)?.try_into().ok()?);
            Some((time, clock(usize::from(*data.get(times * 8 + at)?))?))
        };
        let changes = (0..times).map(change).collect::<Option<Vec<_>>>()?;
        let end = times * 9 + kinds * 6 + letters + leaps * 12 + standard + utc;
        let rule = data.get(end..).and_then(|rest| rest.strip_prefix(b"\n")).unwrap_or_default();
        let rule = std::str::from_utf8(rule.split(|c| *c == b'\n').next()?).ok()?;
        Some(Self { changes, before: clock(0)?, after: Rule::read(rule) })
    }

    /// How many seconds its clocks are before Greenwich at a time, in seconds since 1970.
    pub fn offset(&self, time: i64) -> i64 {
        let known = self.changes.partition_point(|(change, _)| *change <= time);
        match (known.checked_sub(1).map(|at| self.changes[at].1), &self.after) {
            // What comes after the last change follows from the rule.
            (_, Some(rule)) if known == self.changes.len() => rule.at(time),
            (Some(offset), _) => offset,
            (None, _) => self.before,
        }
    }

    /// The time since 1970 at which its clocks show this. An hour that is left out in the spring is moved to
    /// the one after it, and of one that comes twice it is the first.
    pub fn time_of(&self, shown: i64) -> i64 {
        let early = shown - self.offset(shown - DAY);
        let late = shown - self.offset(shown + DAY);
        [early, late].into_iter().find(|time| time + self.offset(*time) == shown).unwrap_or(early)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i64, month: u32, day: i64, hour: i64) -> i64 {
        day_of(year, month, day) * DAY + hour * 3600
    }

    #[test]
    fn clocks_change_by_the_rule() {
        let zone = |rule: &str| Zone { after: Rule::read(rule), ..Zone::default() };
        let berlin = zone("CET-1CEST,M3.5.0,M10.5.0/3");
        assert_eq!([berlin.offset(at(2050, 1, 1, 0)), berlin.offset(at(2050, 7, 1, 0))], [3600, 7200]);
        // The last Sunday of March 2027 is the 28th, and the change is at one in Greenwich.
        assert_eq!([berlin.offset(at(2027, 3, 28, 1) - 1), berlin.offset(at(2027, 3, 28, 1))], [3600, 7200]);
        assert_eq!(
            [berlin.offset(at(2027, 10, 31, 1) - 1), berlin.offset(at(2027, 10, 31, 1))],
            [7200, 3600]
        );
        // In the south the summer lies over the new year.
        let sydney = zone("AEST-10AEDT,M10.1.0,M4.1.0/3");
        assert_eq!([sydney.offset(at(2030, 1, 1, 0)), sydney.offset(at(2030, 7, 1, 0))], [39_600, 36_000]);
        assert_eq!(zone("<+07>-7").offset(0), 25_200);
        assert_eq!(zone("<-03>3<-02>,M3.5.0/-2,M10.5.0/-1").offset(at(2030, 7, 1, 0)), -7200);
        assert_eq!(zone("EST5EDT,J60/2,300/2").offset(at(2030, 6, 1, 0)), -14_400);
        for odd in
            ["", "CET", "CET-1CEST", "CET-1CEST,M13.1.0,M1.1.0", "X9999", "CET-1CEST,M3.5.0", "<", "A1B2C3"]
        {
            assert_eq!(Rule::read(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_shown_time_is_found_again() {
        let berlin = Zone { after: Rule::read("CET-1CEST,M3.5.0,M10.5.0/3"), ..Zone::default() };
        for shown in [at(2027, 1, 5, 9), at(2027, 7, 5, 9), at(2027, 3, 28, 4), at(2027, 10, 31, 1)] {
            let time = berlin.time_of(shown);
            assert_eq!(time + berlin.offset(time), shown);
        }
        // Half past two is not there on that night, and twice on the other one.
        let (left_out, twice) = (at(2027, 3, 28, 2) + 1800, at(2027, 10, 31, 2) + 1800);
        assert_eq!(berlin.time_of(left_out), at(2027, 3, 28, 1) + 1800);
        assert_eq!(berlin.time_of(twice), at(2027, 10, 31, 0) + 1800);
    }

    #[test]
    fn zones_of_the_system_are_read() {
        assert_eq!(Zone::read(b"TZif2"), None);
        assert_eq!(Zone::read(&[b"TZif2".as_slice(), &[0xff; 80]].concat()), None);
        for odd in ["", "../../../etc/passwd", "/etc/localtime", "Europe", "Europe//Berlin", "a\0b", "."] {
            assert_eq!(Zone::named(odd), None, "{odd:?}");
        }
        let Some(berlin) = Zone::named("Europe/Berlin") else { return };
        // Before the first law about it, in the war, and today.
        assert_eq!(berlin.offset(at(1850, 1, 1, 0)), 3208);
        assert_eq!([berlin.offset(at(1945, 6, 15, 0)), berlin.offset(at(2026, 7, 1, 0))], [10_800, 7200]);
        // The same rule in a file that leaves out what follows from it.
        let short = Zone {
            changes: berlin.changes.iter().copied().filter(|(time, _)| *time < at(1997, 1, 1, 0)).collect(),
            ..berlin.clone()
        };
        for month in 1..=12 {
            assert_eq!(short.offset(at(2026, month, 15, 0)), berlin.offset(at(2026, month, 15, 0)));
        }
    }
}
