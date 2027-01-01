//! Days and times as .ics files write them.

use std::collections::HashMap;

use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::text::{Line, Part};

/// When something is, in the way its file says it.
#[derive(Clone, Debug, PartialEq)]
pub enum Moment {
    /// A whole day, wherever somebody is.
    Day(Date),
    Utc(Timestamp),
    /// By the clocks of a zone, which the file calls so.
    Zoned(DateTime, String, TimeZone),
    /// By the clock of whoever looks at it.
    Floating(DateTime),
}

impl Moment {
    pub fn read(line: &Line, zones: &Zones) -> Option<Self> {
        Self::read_value(&line.value, line.param("TZID"), zones)
    }

    /// Also one of several values in a line.
    pub fn read_value(value: &str, zone: Option<&str>, zones: &Zones) -> Option<Self> {
        let value = value.trim();
        if let Some(date) = read_date(value) {
            return Some(Self::Day(date));
        }
        let (time, is_utc) = value.strip_suffix(['Z', 'z']).map_or((value, false), |time| (time, true));
        let (date, time) = time.split_once(['T', 't'])?;
        let part = |from: usize| time.get(from..from + 2)?.parse::<i8>().ok();
        // A minute can have a second more, but no clock here has it.
        let second = if time.len() == 4 { 0 } else { part(4)?.min(59) };
        if !matches!(time.len(), 4 | 6) || !time.is_ascii() {
            return None;
        }
        let time = DateTime::from_parts(read_date(date)?, jiff::civil::Time::new(part(0)?, part(2)?, second, 0).ok()?);
        if is_utc {
            return Some(Self::Utc(time.to_zoned_datetime(TimeZone::UTC).ok()?.timestamp()));
        }
        Some(match zone {
            Some(name) => Self::Zoned(time, name.into(), zones.get(name)),
            None => Self::Floating(time),
        })
    }

    pub fn is_day(&self) -> bool {
        matches!(self, Self::Day(_))
    }

    /// By its own clock.
    pub fn civil(&self) -> DateTime {
        match self {
            Self::Day(date) => date.to_datetime(jiff::civil::Time::midnight()),
            Self::Utc(time) => time.to_zoned_datetime(TimeZone::UTC).datetime(),
            Self::Zoned(time, ..) | Self::Floating(time) => *time,
        }
    }

    /// Another time in the same way.
    pub fn at(&self, civil: DateTime) -> Self {
        match self {
            Self::Day(_) => Self::Day(civil.date()),
            Self::Utc(before) => Self::Utc(instant(civil, &TimeZone::UTC).unwrap_or(*before)),
            Self::Zoned(_, name, zone) => Self::Zoned(civil, name.clone(), zone.clone()),
            Self::Floating(_) => Self::Floating(civil),
        }
    }

    /// The same way of writing for a time that is told by the clock here.
    pub fn told_here(&self, civil: DateTime, here: &TimeZone) -> Self {
        let zone = match self {
            Self::Day(_) | Self::Floating(_) => return self.at(civil),
            Self::Utc(_) => &TimeZone::UTC,
            Self::Zoned(_, _, zone) => zone,
        };
        let there = instant(civil, here).map(|time| time.to_zoned_datetime(zone.clone()).datetime());
        self.at(there.unwrap_or(civil))
    }

    /// Where a day begins at another time than usual, or a time does not exist, it is the next one that does.
    pub fn instant(&self, here: &TimeZone) -> Option<Timestamp> {
        match self {
            Self::Utc(time) => Some(*time),
            Self::Zoned(time, _, zone) => instant(*time, zone),
            Self::Day(_) | Self::Floating(_) => instant(self.civil(), here),
        }
    }

    pub fn line(&self, name: &str) -> Line {
        let written = |time: &DateTime| time.strftime("%Y%m%dT%H%M%S").to_string();
        match self {
            Self::Day(date) => Line::new(name, &[("VALUE", "DATE")], &date.strftime("%Y%m%d").to_string()),
            Self::Utc(_) => Line::new(name, &[], &(written(&self.civil()) + "Z")),
            Self::Zoned(time, zone, _) => Line::new(name, &[("TZID", zone)], &written(time)),
            Self::Floating(time) => Line::new(name, &[], &written(time)),
        }
    }
}

pub fn instant(civil: DateTime, zone: &TimeZone) -> Option<Timestamp> {
    civil.to_zoned_datetime(zone.clone()).ok().map(|time| time.timestamp())
}

fn read_date(text: &str) -> Option<Date> {
    if text.len() != 8 || !text.bytes().all(|sign| sign.is_ascii_digit()) {
        return None;
    }
    Date::new(text[..4].parse().ok()?, text[4..6].parse().ok()?, text[6..].parse().ok()?).ok()
}

/// How long something is: whole days follow the calendar, and the rest the clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Long {
    pub days: i32,
    pub seconds: i64,
}

impl Long {
    /// Such as `P1D`, `-PT15M` or `P1DT2H`.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let (text, sign) = match text.strip_prefix('-') {
            Some(rest) => (rest, -1),
            None => (text.strip_prefix('+').unwrap_or(text), 1),
        };
        let (mut long, mut rest, mut in_time) = (Self::default(), text.strip_prefix(['P', 'p'])?, false);
        if rest.is_empty() {
            return None;
        }
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix(['T', 't']).filter(|_| !in_time) {
                (rest, in_time) = (after, true);
                continue;
            }
            let end = rest.find(|sign: char| !sign.is_ascii_digit())?;
            // Nothing in a calendar takes longer than this.
            let number: i32 = rest[..end].parse().ok().filter(|number| *number <= 10_000_000)?;
            match (rest.as_bytes()[end].to_ascii_uppercase(), in_time) {
                (b'W', false) => long.days = long.days.checked_add(number.checked_mul(7)?)?,
                (b'D', false) => long.days = long.days.checked_add(number)?,
                (b'H', true) => long.seconds += i64::from(number) * 3600,
                (b'M', true) => long.seconds += i64::from(number) * 60,
                (b'S', true) => long.seconds += i64::from(number),
                _ => return None,
            }
            rest = &rest[end + 1..];
        }
        Some(Self { days: long.days.checked_mul(sign)?, seconds: long.seconds * i64::from(sign) })
    }

    pub fn after(self, moment: &Moment, here: &TimeZone) -> Option<Timestamp> {
        let day = moment.at(moment.civil().checked_add(i64::from(self.days).days()).ok()?);
        day.instant(here)?.checked_add(SignedDuration::from_secs(self.seconds)).ok()
    }

    /// Without looking at days that are longer or shorter than others.
    pub fn whole_seconds(self) -> i64 {
        i64::from(self.days) * 86_400 + self.seconds
    }
}

/// The zones that a file names.
#[derive(Clone, Debug, Default)]
pub struct Zones {
    named: HashMap<String, TimeZone>,
    here: Option<TimeZone>,
}

impl Zones {
    pub fn read(calendar: &Part, here: &TimeZone) -> Self {
        let mut named = HashMap::new();
        for part in calendar.parts("VTIMEZONE") {
            let Some(name) = part.line("TZID").map(|line| line.value.clone()) else { continue };
            let place = part.line("X-LIC-LOCATION").and_then(|line| known(&line.value));
            // Outlook has names of its own, and only says how the clocks go there.
            if let Some(zone) = known(&name).or(place).or_else(|| described(part)) {
                named.insert(name, zone);
            }
        }
        Self { named, here: Some(here.clone()) }
    }

    /// One that nobody knows is as here.
    fn get(&self, name: &str) -> TimeZone {
        let zone = self.named.get(name).cloned().or_else(|| known(name));
        zone.or_else(|| self.here.clone()).unwrap_or(TimeZone::UTC)
    }
}

/// `Asia/Bangkok`, also behind the name of whoever wrote it, as in `/citadel.org/20210101_1/Asia/Bangkok`.
fn known(name: &str) -> Option<TimeZone> {
    let mut rest = name.trim();
    loop {
        // Not `localtime` or another word that happens to be a file there.
        if (rest.contains('/') || rest == "UTC")
            && let Ok(zone) = TimeZone::get(rest)
        {
            return Some(zone);
        }
        (_, rest) = rest.split_once('/')?;
    }
}

/// From the rules by which the clocks change there.
fn described(part: &Part) -> Option<TimeZone> {
    let latest = |name| {
        let all = part.parts(name);
        all.max_by_key(|part| part.line("DTSTART").map(|line| line.value.clone()))
    };
    let offset = |part: &Part| read_offset(&part.line("TZOFFSETTO")?.value);
    let standard = latest("STANDARD").or_else(|| latest("DAYLIGHT"))?;
    let usual = offset(standard)?;
    let summer = latest("DAYLIGHT").and_then(|summer| Some((offset(summer)?, change(summer)?, change(standard)?)));
    let text = match summer {
        Some((summer, begins, ends)) if summer != usual => {
            // Any names will do.
            format!("AAA{}BBB{},{begins},{ends}", posix(usual), posix(summer))
        }
        _ => format!("AAA{}", posix(usual)),
    };
    TimeZone::posix(&text).ok()
}

/// `+0700` or `-033000`, in seconds.
fn read_offset(text: &str) -> Option<i32> {
    let text = text.trim();
    let (sign, digits) = match text.split_at_checked(1)? {
        ("-", rest) => (-1, rest),
        ("+", rest) => (1, rest),
        _ => (1, text),
    };
    let part = |from: usize| digits.get(from..from + 2)?.parse::<i32>().ok();
    Some(sign * (part(0)? * 3600 + part(2)? * 60 + part(4).unwrap_or(0)))
}

/// POSIX counts to the west.
fn posix(offset: i32) -> String {
    let (sign, all) = (if offset > 0 { "-" } else { "" }, offset.abs());
    format!("{sign}{}:{:02}:{:02}", all / 3600, all / 60 % 60, all % 60)
}

/// `M3.5.0/2:00:00`: when in a year the clocks change.
fn change(part: &Part) -> Option<String> {
    let start = Moment::read(part.line("DTSTART")?, &Zones::default())?.civil();
    let rule = part.line("RRULE").map_or("", |line| &line.value).to_ascii_uppercase();
    let get = |name: &str| rule.split(';').find_map(|part| part.strip_prefix(name)?.strip_prefix('='));
    let month = get("BYMONTH").and_then(|month| month.parse::<i8>().ok()).unwrap_or(start.month());
    let day = get("BYDAY").unwrap_or_default();
    let (number, day) = day.split_at(day.len().saturating_sub(2));
    let week = match (number.trim_start_matches('+').parse::<i8>(), get("BYMONTHDAY")) {
        (Ok(number), _) if number < 0 => 5,
        (Ok(number), _) => number,
        (_, Some(days)) => (days.split(',').next()?.parse::<i8>().ok()? - 1).div_euclid(7) + 1,
        _ => (start.day() - 1) / 7 + 1,
    };
    let day = weekday(day).unwrap_or(start.weekday()).to_sunday_zero_offset();
    (1..=5).contains(&week).then(|| format!("M{month}.{week}.{day}/{}", start.time().strftime("%H:%M:%S")))
}

pub const DAYS: [(&str, Weekday); 7] = [
    ("MO", Weekday::Monday),
    ("TU", Weekday::Tuesday),
    ("WE", Weekday::Wednesday),
    ("TH", Weekday::Thursday),
    ("FR", Weekday::Friday),
    ("SA", Weekday::Saturday),
    ("SU", Weekday::Sunday),
];

pub fn weekday(name: &str) -> Option<Weekday> {
    DAYS.into_iter().find(|(known, _)| *known == name).map(|(_, day)| day)
}

/// How the clocks go in a zone, for programs that do not know it by its name. A file has to have that.
pub fn describe(name: &str, zone: &TimeZone, day: Date) -> Part {
    let mut part = Part::new("VTIMEZONE");
    part.set(Line::new("TZID", &[], name));
    // From the year before on, or the event could begin before all rules.
    let begin = Date::new(day.year().max(2) - 1, 1, 1).ok().and_then(|day| instant(Moment::Day(day).civil(), zone));
    let mut offset = begin.map_or(Offset::UTC, |begin| zone.to_offset(begin));
    let end = begin.and_then(|begin| begin.checked_add(SignedDuration::from_hours(366 * 24)).ok());
    let mut changes = Vec::new();
    if let (Some(begin), Some(end)) = (begin, end) {
        for change in zone.following(begin).take_while(|change| change.timestamp() < end).take(2) {
            changes.push((change.timestamp(), offset, change.offset(), change.dst().is_dst()));
            offset = change.offset();
        }
    }
    let mut add = |from: Offset, to: Offset, is_summer: bool, start: String, rule: Option<String>| {
        let mut one = Part::new(if is_summer { "DAYLIGHT" } else { "STANDARD" });
        one.set(Line::new("DTSTART", &[], &start));
        rule.into_iter().for_each(|rule| one.set(Line::new("RRULE", &[], &rule)));
        one.set(Line::new("TZOFFSETFROM", &[], &written_offset(from)));
        one.set(Line::new("TZOFFSETTO", &[], &written_offset(to)));
        part.items.push(crate::text::Item::Part(one));
    };
    if changes.len() < 2 {
        add(offset, offset, false, "19700101T000000".into(), None);
        return part;
    }
    for (time, from, to, is_summer) in changes {
        let at = from.to_datetime(time);
        let is_last = at.day() + 7 > at.date().days_in_month();
        let week = if is_last { -1 } else { (at.day() - 1) / 7 + 1 };
        let day = DAYS.iter().find(|(_, day)| *day == at.weekday()).map_or("SU", |(name, _)| name);
        let rule = format!("FREQ=YEARLY;BYMONTH={};BYDAY={week}{day}", at.month());
        add(from, to, is_summer, at.strftime("%Y%m%dT%H%M%S").to_string(), Some(rule));
    }
    part
}

fn written_offset(offset: Offset) -> String {
    let all = offset.seconds();
    let (sign, all) = (if all < 0 { '-' } else { '+' }, all.abs());
    format!("{sign}{:02}{:02}", all / 3600, all / 60 % 60)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;

    use super::{Long, Moment, Zones, describe};
    use crate::text::{Item, Line, Part, read};

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).unwrap()
    }

    fn moment(line: &Line, zones: &Zones) -> String {
        let moment = Moment::read(line, zones).unwrap();
        // It is written as it was read.
        assert_eq!(Moment::read(&moment.line("DTSTART"), zones).as_ref(), Some(&moment));
        moment.instant(&zone("Asia/Bangkok")).unwrap().to_string()
    }

    #[test]
    fn times_are_written_in_four_ways() {
        let zones = Zones::read(&Part::new("VCALENDAR"), &zone("Asia/Bangkok"));
        let time = |params: &[(&str, &str)], value| moment(&Line::new("DTSTART", params, value), &zones);
        assert_eq!(time(&[("VALUE", "DATE")], "20270102"), "2027-01-01T17:00:00Z");
        assert_eq!(time(&[], "20270102T090000Z"), "2027-01-02T09:00:00Z");
        assert_eq!(time(&[], "20270102T090000"), "2027-01-02T02:00:00Z");
        assert_eq!(time(&[("TZID", "Europe/Berlin")], "20270702T090000"), "2027-07-02T07:00:00Z");
        assert_eq!(time(&[("TZID", "/citadel.org/2021_1/Europe/Berlin")], "20270102T0900"), "2027-01-02T08:00:00Z");
        assert_eq!(time(&[("TZID", "Nowhere")], "20270102T090060"), "2027-01-02T02:00:59Z");
        for wrong in ["", "2027", "20270230", "20270102T", "20270102T250000", "20270102T09", "ปี270102T090000"] {
            assert_eq!(Moment::read(&Line::new("DTSTART", &[], wrong), &zones), None, "{wrong}");
        }
    }

    #[test]
    fn a_zone_of_outlook_is_known_by_its_rules() {
        let text = "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:W. Europe Standard Time\nBEGIN:STANDARD\n\
            DTSTART:16010101T030000\nTZOFFSETFROM:+0200\nTZOFFSETTO:+0100\n\
            RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\nEND:STANDARD\nBEGIN:DAYLIGHT\n\
            DTSTART:16010101T020000\nTZOFFSETFROM:+0100\nTZOFFSETTO:+0200\n\
            RRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\nEND:DAYLIGHT\nEND:VTIMEZONE\nBEGIN:VTIMEZONE\n\
            TZID:SE Asia Standard Time\nBEGIN:STANDARD\nDTSTART:16010101T000000\nTZOFFSETFROM:+0700\n\
            TZOFFSETTO:+0700\nEND:STANDARD\nEND:VTIMEZONE\nEND:VCALENDAR\n";
        let zones = Zones::read(&read(text.as_bytes()).unwrap(), &TimeZone::UTC);
        let time = |zone, value| moment(&Line::new("DTSTART", &[("TZID", zone)], value), &zones);
        assert_eq!(time("W. Europe Standard Time", "20270327T090000"), "2027-03-27T08:00:00Z");
        assert_eq!(time("W. Europe Standard Time", "20270328T090000"), "2027-03-28T07:00:00Z");
        assert_eq!(time("W. Europe Standard Time", "20271031T090000"), "2027-10-31T08:00:00Z");
        assert_eq!(time("SE Asia Standard Time", "20270701T090000"), "2027-07-01T02:00:00Z");
    }

    #[test]
    fn a_zone_that_we_describe_is_understood_by_others() {
        for (name, days) in [
            ("Europe/Berlin", [date(2027, 1, 5), date(2027, 3, 28), date(2027, 10, 31)]),
            ("America/New_York", [date(2027, 3, 14), date(2027, 11, 7), date(2027, 11, 8)]),
            ("Australia/Sydney", [date(2027, 4, 4), date(2027, 10, 3), date(2027, 12, 1)]),
            ("Asia/Bangkok", [date(2027, 1, 1), date(2027, 6, 1), date(2027, 12, 1)]),
            ("America/St_Johns", [date(2027, 1, 1), date(2027, 6, 1), date(2027, 12, 1)]),
        ] {
            let mut calendar = Part::new("VCALENDAR");
            calendar.items.push(Item::Part(describe(name, &zone(name), days[0])));
            let mut bytes = Vec::new();
            calendar.write(&mut bytes);
            // Under a name that nobody knows only the rules count.
            let text = String::from_utf8(bytes).unwrap().replace(name, "Ours");
            let zones = Zones::read(&read(text.as_bytes()).unwrap(), &TimeZone::UTC);
            for day in days {
                let noon = day.at(12, 0, 0, 0);
                let ours = Moment::Zoned(noon, "Ours".into(), zones.get("Ours")).instant(&TimeZone::UTC);
                let real = Moment::Zoned(noon, name.into(), zone(name)).instant(&TimeZone::UTC);
                assert_eq!(ours, real, "{name} {day}\n{text}");
            }
        }
    }

    #[test]
    fn a_while_is_read() {
        let long = |text| Long::read(text).map(|long| (long.days, long.seconds));
        assert_eq!((long("-PT15M"), long("P1D"), long("P2W")), (Some((0, -900)), Some((1, 0)), Some((14, 0))));
        assert_eq!(
            (long("P1DT2H30M5S"), long("+PT0S"), long("PT9H")),
            (Some((1, 9005)), Some((0, 0)), Some((0, 32400)))
        );
        for wrong in ["", "P", "15M", "PT", "P1H", "PT1D", "P1", "PTTT", "P99999999999D", "P-1D"] {
            assert!(matches!(long(wrong), None | Some((0, 0))), "{wrong}");
        }
    }
}
