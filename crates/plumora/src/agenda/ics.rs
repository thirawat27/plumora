//! Reads files with appointments, as RFC 5545 describes them. They come from anywhere: whatever is in them, it
//! takes little time and little memory, and what cannot be read is left out.

use super::repeat::Rule;
use super::{DAY, Draft, Entry, Source, day_of};
use crate::system::zone::Zone;
use std::collections::HashMap;
use std::sync::Arc;

/// What is read of one file, of one line, and how often something can be left out.
pub const MOST_BYTES: usize = 16 << 20;
const MOST_EVENTS: usize = 20_000;
const MOST_IN_LINE: usize = 4096;
const MOST_LEFT_OUT: usize = 2000;
const LONGEST_TEXT: usize = 300;
/// Nothing takes longer than ten years.
const LONGEST: i64 = 3660 * DAY;
/// What is shown at once, of all calendars together.
pub const MOST_ENTRIES: usize = 5000;

/// A clock: of Greenwich, of wherever somebody is, or of a zone.
#[derive(Clone, Debug, PartialEq)]
pub enum Clock {
    Greenwich,
    Here,
    Zone(Arc<Zone>),
}

/// What a clock shows, in seconds since 1970, or a whole day.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub shown: i64,
    pub clock: Clock,
    pub is_day: bool,
}

impl Moment {
    /// Its time in Greenwich. `here` is the zone of this computer.
    pub fn time(&self, here: &Zone) -> i64 {
        match &self.clock {
            Clock::Greenwich => self.shown,
            Clock::Here => here.time_of(self.shown),
            Clock::Zone(zone) => zone.time_of(self.shown),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub uid: String,
    title: String,
    place: String,
    start: Moment,
    length: i64,
    rule: Option<Rule>,
    left_out: Vec<Moment>,
    /// The time of the rule in whose place this is.
    instead: Option<Moment>,
    is_cancelled: bool,
    pub is_own: bool,
    /// Whether others are invited: a server can write to them when something changes.
    has_guests: bool,
    /// Whether it takes place more than once, also by a rule that cannot be read.
    is_repeated: bool,
    pub source: Option<Arc<Source>>,
    pub can_change: bool,
}

/// The appointments of a file.
pub fn read(file: &[u8]) -> Vec<Event> {
    let mut zones = HashMap::new();
    let mut all: Vec<Event> = Vec::new();
    // The names of the parts that are open. Only what stands directly in an appointment is about it, and not
    // what is in its reminders.
    let mut open: Vec<String> = Vec::new();
    let mut draft = Raw::default();
    for line in Lines(&file[..file.len().min(MOST_BYTES)]) {
        let Some((name, about, value)) = parts(&line) else { continue };
        match &name[..] {
            "BEGIN" => {
                if open.len() > 16 {
                    return all;
                }
                open.push(value.trim().to_ascii_uppercase());
                if open.last().is_some_and(|name| name == "VEVENT") {
                    draft = Raw::default();
                }
            }
            "END" => {
                if open.pop().is_some_and(|name| name == "VEVENT") {
                    all.extend(std::mem::take(&mut draft).event());
                    if all.len() >= MOST_EVENTS {
                        break;
                    }
                }
            }
            _ if open.last().is_some_and(|name| name == "VEVENT") => {
                draft.take(&name, about, value, &mut zones)
            }
            _ => {}
        }
    }
    join(all)
}

/// A time of a rule that was moved has an appointment of its own, and is not at its old time any more.
fn join(mut all: Vec<Event>) -> Vec<Event> {
    let mut moved: HashMap<String, Vec<Moment>> = HashMap::new();
    for event in &all {
        if let Some(instead) = &event.instead {
            moved.entry(event.uid.clone()).or_default().push(instead.clone());
        }
    }
    for event in all.iter_mut().filter(|event| event.instead.is_none() && event.rule.is_some()) {
        if let Some(moved) = moved.remove(&event.uid) {
            event.left_out.extend(moved);
        }
    }
    all.retain(|event| !event.is_cancelled);
    all
}

/// The lines of a file, of which a long one goes on after a line break and a space. A letter can be cut there.
struct Lines<'a>(&'a [u8]);

impl Iterator for Lines<'_> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        if self.0.is_empty() {
            return None;
        }
        let mut line: Vec<u8> = Vec::new();
        loop {
            let end = self.0.iter().position(|c| *c == b'\n').unwrap_or(self.0.len());
            let part = self.0[..end].strip_suffix(b"\r").unwrap_or(&self.0[..end]);
            let room = MOST_IN_LINE.saturating_sub(line.len());
            line.extend(&part[..part.len().min(room)]);
            self.0 = self.0.get(end + 1..).unwrap_or_default();
            match self.0.first() {
                Some(b' ' | b'\t') => self.0 = &self.0[1..],
                _ => return Some(String::from_utf8_lossy(&line).into_owned()),
            }
        }
    }
}

/// The name of a line, what it says about its value, and the value.
fn parts(line: &str) -> Option<(String, &str, &str)> {
    let mut is_quoted = false;
    let colon = line.char_indices().find(|(_, letter)| {
        is_quoted ^= *letter == '"';
        *letter == ':' && !is_quoted
    });
    let (head, value) = (&line[..colon?.0], &line[colon?.0 + 1..]);
    let (name, about) = head.split_once(';').unwrap_or((head, ""));
    // Some write the calendar before the name: `x.DTSTART`.
    Some((name.rsplit('.').next()?.trim().to_ascii_uppercase(), about, value))
}

fn about<'a>(all: &'a str, name: &str) -> Option<&'a str> {
    all.split(';').find_map(|part| {
        let (known, value) = part.split_once('=')?;
        known.trim().eq_ignore_ascii_case(name).then(|| value.trim().trim_matches('"'))
    })
}

type Zones = HashMap<String, Option<Arc<Zone>>>;

#[derive(Default)]
struct Raw {
    uid: String,
    title: String,
    place: String,
    start: Option<Moment>,
    end: Option<Moment>,
    length: Option<i64>,
    rule: Option<Rule>,
    left_out: Vec<Moment>,
    instead: Option<Moment>,
    is_cancelled: bool,
    has_guests: bool,
    /// Whether it takes place more than once, also by a rule that cannot be read.
    is_repeated: bool,
}

impl Raw {
    fn take(&mut self, name: &str, about: &str, value: &str, zones: &mut Zones) {
        match name {
            "UID" => self.uid = value.trim().chars().take(LONGEST_TEXT).collect(),
            "SUMMARY" => self.title = text(value),
            "LOCATION" => self.place = text(value),
            "DTSTART" => self.start = moment(about, value, zones),
            "DTEND" => self.end = moment(about, value, zones),
            "DURATION" => self.length = duration(value),
            "RRULE" => {
                self.rule = Rule::read(value);
                self.is_repeated = true;
            }
            "RDATE" => self.is_repeated = true,
            "ATTENDEE" | "ORGANIZER" => self.has_guests = true,
            "RECURRENCE-ID" => self.instead = moment(about, value, zones),
            "STATUS" => self.is_cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
            "EXDATE" => {
                let room = MOST_LEFT_OUT.saturating_sub(self.left_out.len());
                self.left_out
                    .extend(value.split(',').take(room).filter_map(|value| moment(about, value, zones)));
            }
            _ => {}
        }
    }

    fn event(self) -> Option<Event> {
        let start = self.start?;
        let length = match (&self.end, self.length) {
            // Both ends can be in zones of their own.
            (Some(end), _) if end.is_day == start.is_day => {
                let here = Zone::default();
                if start.is_day { end.shown - start.shown } else { end.time(&here) - start.time(&here) }
            }
            (_, Some(length)) => length,
            _ if start.is_day => DAY,
            _ => 0,
        };
        let least = if start.is_day { DAY } else { 0 };
        Some(Event {
            uid: self.uid,
            title: self.title,
            place: self.place,
            length: length.clamp(least, LONGEST),
            start,
            rule: self.rule,
            left_out: self.left_out,
            instead: self.instead,
            is_cancelled: self.is_cancelled,
            is_own: false,
            has_guests: self.has_guests,
            is_repeated: self.is_repeated,
            source: None,
            can_change: false,
        })
    }
}

/// `Lunch\, then coffee`, on one line.
fn text(value: &str) -> String {
    let mut text = String::new();
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        let letter = match letter {
            '\\' => match letters.next() {
                Some('n' | 'N') => ' ',
                Some(other) => other,
                None => break,
            },
            other => other,
        };
        text.push(if letter.is_control() { ' ' } else { letter });
        if text.len() > LONGEST_TEXT * 4 {
            break;
        }
    }
    text.trim().chars().take(LONGEST_TEXT).collect()
}

/// `20261224` or `20261224T180000`, with a `Z` for Greenwich.
fn shown(value: &str) -> Option<(i64, bool, bool)> {
    let value = value.trim();
    let (value, is_greenwich) = value.strip_suffix(['Z', 'z']).map_or((value, false), |value| (value, true));
    let (date, time) = value.split_once(['T', 't']).map_or((value, None), |(date, time)| (date, Some(time)));
    let digits = |text: &str, count: usize| text.len() == count && text.bytes().all(|c| c.is_ascii_digit());
    if !digits(date, 8) {
        return None;
    }
    let number = |text: &str| text.parse::<i64>().ok();
    let (year, month, day) = (number(&date[..4])?, number(&date[4..6])?, number(&date[6..])?);
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = day_of(year, month as u32, day);
    let Some(time) = time else { return Some((days * DAY, false, true)) };
    if !digits(time, 6) {
        return None;
    }
    let (hour, minute, second) = (number(&time[..2])?, number(&time[2..4])?, number(&time[4..])?);
    // A minute can have a second more, once in some years.
    let is_time = hour < 24 && minute < 60 && second <= 60;
    is_time.then_some((days * DAY + hour * 3600 + minute * 60 + second.min(59), is_greenwich, false))
}

/// The end of a rule: the last second on which something can start, and whether that is in Greenwich.
pub fn until(value: &str) -> Option<(i64, bool)> {
    let (shown, is_greenwich, is_day) = shown(value)?;
    Some((if is_day { shown + DAY - 1 } else { shown }, is_greenwich))
}

fn moment(words: &str, value: &str, zones: &mut Zones) -> Option<Moment> {
    let (shown, is_greenwich, is_day) = shown(value)?;
    let clock = match about(words, "TZID") {
        _ if is_day => Clock::Here,
        _ if is_greenwich => Clock::Greenwich,
        Some(name) => {
            // A file full of names would have this look for as many files.
            if zones.len() > 200 && !zones.contains_key(name) {
                return Some(Moment { shown, clock: Clock::Here, is_day });
            }
            let zone = zones.entry(name.to_string()).or_insert_with(|| zone(name).map(Arc::new));
            zone.clone().map_or(Clock::Here, Clock::Zone)
        }
        None => Clock::Here,
    };
    Some(Moment { shown, clock, is_day })
}

/// A zone by its name in the system, also with the name of a program before it, or by the one that Windows has.
fn zone(name: &str) -> Option<Zone> {
    let parts: Vec<&str> = name.split('/').collect();
    let ends = (0..parts.len().min(8)).map(|start| parts[start..].join("/"));
    let known = ends.filter(|name| !name.is_empty()).find_map(|name| Zone::named(&name));
    known.or_else(|| Zone::named(WINDOWS.iter().find(|(known, _)| *known == name)?.1))
}

/// Outlook and Exchange write these. From the table of the Unicode Consortium.
const WINDOWS: [(&str, &str); 42] = [
    ("Arab Standard Time", "Asia/Riyadh"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Argentina Standard Time", "America/Argentina/Buenos_Aires"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("Bangladesh Standard Time", "Asia/Dhaka"),
    ("Central America Standard Time", "America/Guatemala"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Central Standard Time", "America/Chicago"),
    ("Central Standard Time (Mexico)", "America/Mexico_City"),
    ("China Standard Time", "Asia/Shanghai"),
    ("E. Africa Standard Time", "Africa/Nairobi"),
    ("E. Australia Standard Time", "Australia/Brisbane"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Eastern Standard Time", "America/New_York"),
    ("Egypt Standard Time", "Africa/Cairo"),
    ("FLE Standard Time", "Europe/Kyiv"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("India Standard Time", "Asia/Kolkata"),
    ("Iran Standard Time", "Asia/Tehran"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("Mountain Standard Time", "America/Denver"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Pakistan Standard Time", "Asia/Karachi"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("SA Pacific Standard Time", "America/Bogota"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("South Africa Standard Time", "Africa/Johannesburg"),
    ("Taipei Standard Time", "Asia/Taipei"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("W. Central Africa Standard Time", "Africa/Lagos"),
    ("W. Europe Standard Time", "Europe/Berlin"),
];

/// `PT1H30M`, `P2D` or `P1W`. Nothing takes less than no time.
fn duration(value: &str) -> Option<i64> {
    let value = value.trim().to_ascii_uppercase();
    let mut rest = value.strip_prefix('+').unwrap_or(&value).strip_prefix('P')?;
    let (mut all, mut is_time) = (0_i64, false);
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('T') {
            (rest, is_time) = (after, true);
            continue;
        }
        let end = rest.find(|c: char| !c.is_ascii_digit())?;
        let number: i64 = rest[..end].parse().ok()?;
        let unit = match (rest.as_bytes()[end], is_time) {
            (b'W', false) => 7 * DAY,
            (b'D', false) => DAY,
            (b'H', true) => 3600,
            (b'M', true) => 60,
            (b'S', true) => 1,
            _ => return None,
        };
        all = all.saturating_add(number.saturating_mul(unit));
        rest = &rest[end + 1..];
    }
    Some(all)
}

impl Event {
    /// Whether it is one appointment of one person, so that a new title or time says all.
    pub fn is_simple(&self) -> bool {
        !self.is_repeated && self.instead.is_none() && !self.has_guests && !self.uid.is_empty()
    }

    /// When it takes place between two moments on the clock here.
    pub fn entries(&self, from: i64, to: i64, here: &Zone) -> Vec<Entry> {
        // On its own clock it can be a day earlier or later.
        let (early, late) =
            (from.saturating_sub(self.length).saturating_sub(2 * DAY), to.saturating_add(2 * DAY));
        let mut starts = match &self.rule {
            Some(rule) => rule.starts(self.start.shown, early, late),
            None => vec![self.start.shown],
        };
        let at = |shown: i64| Moment { shown, ..self.start.clone() }.time(here);
        if let Some((until, true)) = self.rule.as_ref().and_then(|rule| rule.until) {
            // The rule only knows its own clock, on which this end is somewhere else.
            starts.retain(|start| at(*start) <= until);
        }
        if !self.left_out.is_empty() {
            let (days, times): (Vec<&Moment>, Vec<&Moment>) =
                self.left_out.iter().partition(|out| out.is_day);
            let days: Vec<i64> = days.iter().map(|day| day.shown.div_euclid(DAY)).collect();
            let times: Vec<i64> = times.iter().map(|out| out.time(here)).collect();
            starts.retain(|start| !days.contains(&start.div_euclid(DAY)) && !times.contains(&at(*start)));
        }
        let entry = |start: i64| {
            let shown = if self.start.is_day {
                start
            } else {
                let time = at(start);
                time + here.offset(time)
            };
            Entry {
                title: self.title.clone(),
                place: self.place.clone(),
                start: shown,
                end: shown + self.length,
                all_day: self.start.is_day,
                own: self.is_own.then(|| self.uid.clone()),
                source: self.source.clone(),
                can_change: self.can_change && self.is_simple(),
            }
        };
        let is_seen = |entry: &Entry| entry.start < to && (entry.end > from || entry.start >= from);
        starts.into_iter().map(entry).filter(is_seen).take(MOST_ENTRIES).collect()
    }
}

/// A time of Greenwich as it is written, or a whole day.
fn form(time: i64, all_day: bool) -> String {
    let now = crate::shell::Now::at(time);
    let date = format!("{:04}{:02}{:02}", now.year, now.month, now.day);
    if all_day {
        return date;
    }
    let rest = time.rem_euclid(DAY);
    format!("{date}T{:02}{:02}{:02}Z", rest / 3600, rest / 60 % 60, rest % 60)
}

fn line_of_title(title: &str) -> String {
    let mut title: String =
        title.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect();
    for sign in ['\\', ';', ','] {
        title = title.replace(sign, &format!("\\{sign}"));
    }
    format!("SUMMARY:{title}")
}

fn lines_of_times(start: i64, end: i64, all_day: bool) -> [String; 2] {
    let kind = if all_day { ";VALUE=DATE" } else { "" };
    [format!("DTSTART{kind}:{}", form(start, all_day)), format!("DTEND{kind}:{}", form(end, all_day))]
}

fn this_moment() -> i64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |time| time.as_secs() as i64)
}

/// An appointment as it is written into a file. The times are those of Greenwich, or whole days.
pub fn write(uid: &str, title: &str, start: i64, end: i64, all_day: bool) -> String {
    let [begins, ends] = lines_of_times(start, end, all_day);
    let lines = [
        "BEGIN:VEVENT".to_string(),
        format!("UID:{uid}"),
        format!("DTSTAMP:{}", form(this_moment().div_euclid(DAY) * DAY, false)),
        begins,
        ends,
        line_of_title(title),
        "END:VEVENT".to_string(),
    ];
    lines.iter().map(|line| fold(line)).collect()
}

/// The text with one appointment changed, that with this name or the only one. All that the person has not changed
/// stays as it is, also what this desktop does not know. `None` if it is not there once, or not simple.
pub fn changed(text: &str, uid: Option<&str>, before: &Entry, draft: &Draft, here: &Zone) -> Option<String> {
    let is_it = |event: &Event| uid.is_none_or(|uid| event.uid == uid);
    let events = read(text.as_bytes());
    let mut fitting = events.iter().filter(|event| is_it(event));
    let event = fitting.next().filter(|event| event.is_simple())?;
    if fitting.next().is_some() || uid.is_none() && blocks(text) != 1 {
        return None;
    }
    let has_new_title = draft.title != before.title;
    let has_new_time = (draft.start, draft.end, draft.all_day) != (before.start, before.end, before.all_day);
    let mut new = String::new();
    // The parts that are open, and the lines of an appointment with the depth of each.
    let (mut open, mut block): (Vec<String>, Vec<(bool, &str)>) = (Vec::new(), Vec::new());
    for line in whole_lines(text) {
        let bare = Lines(line.as_bytes()).next().unwrap_or_default();
        let (name, _, value) = parts(&bare).unwrap_or_default();
        let begins = name == "BEGIN" && value.trim().eq_ignore_ascii_case("VEVENT");
        if name == "BEGIN" {
            open.push(value.trim().to_ascii_uppercase());
        }
        let place = open.iter().position(|name| name == "VEVENT");
        match place {
            None => new += line,
            Some(place) => block.push((place + 1 == open.len() && !begins, line)),
        }
        if name == "END" && open.pop().is_some_and(|name| name == "VEVENT") {
            let lines = std::mem::take(&mut block);
            let is_this = lines.iter().any(|(is_direct, line)| {
                let bare = Lines(line.as_bytes()).next().unwrap_or_default();
                let part = parts(&bare);
                *is_direct && part.is_some_and(|(name, _, value)| name == "UID" && value.trim() == event.uid)
            });
            if !is_this {
                new.extend(lines.iter().map(|(_, line)| *line));
                continue;
            }
            rewrite(&mut new, &lines, draft, here, has_new_title, has_new_time);
        }
    }
    // What is not closed stays too.
    new.extend(block.iter().map(|(_, line)| *line));
    Some(new)
}

fn rewrite(new: &mut String, lines: &[(bool, &str)], draft: &Draft, here: &Zone, title: bool, time: bool) {
    let mut version = 0;
    let mut kept = String::new();
    for (is_direct, line) in &lines[1..] {
        let bare = Lines(line.as_bytes()).next().unwrap_or_default();
        let (name, _, value) = parts(&bare).filter(|_| *is_direct).unwrap_or_default();
        match &name[..] {
            "SUMMARY" if title => {}
            "DTSTART" | "DTEND" | "DURATION" if time => {}
            "DTSTAMP" | "LAST-MODIFIED" => {}
            "SEQUENCE" => version = value.trim().parse::<u32>().unwrap_or(0),
            _ => kept += line,
        }
    }
    let now = form(this_moment(), false);
    let mut own = vec![
        format!("DTSTAMP:{now}"),
        format!("LAST-MODIFIED:{now}"),
        format!("SEQUENCE:{}", version.saturating_add(1)),
    ];
    if title {
        own.push(line_of_title(&draft.title));
    }
    if time {
        let real = |shown: i64| if draft.all_day { shown } else { here.time_of(shown) };
        own.extend(lines_of_times(real(draft.start), real(draft.end), draft.all_day));
    }
    *new += lines[0].1;
    new.extend(own.iter().map(|line| fold(line)));
    *new += &kept;
}

/// How many appointments there are, also those that cannot be read.
fn blocks(text: &str) -> usize {
    text.lines().filter(|line| line.trim().eq_ignore_ascii_case("BEGIN:VEVENT")).count()
}

/// The lines as they stand there, each with those on which it goes on.
fn whole_lines(text: &str) -> Vec<&str> {
    let (mut all, mut start, mut at) = (Vec::new(), 0, 0);
    for line in text.split_inclusive('\n') {
        if at > start && !line.starts_with([' ', '\t']) {
            all.push(&text[start..at]);
            start = at;
        }
        at += line.len();
    }
    all.extend((at > start).then(|| &text[start..at]));
    all
}

/// A line has at most 75 bytes, and goes on after a space.
fn fold(line: &str) -> String {
    let (mut folded, mut length) = (String::new(), 0);
    for letter in line.chars() {
        if length + letter.len_utf8() > 74 {
            folded += "\r\n ";
            length = 1;
        }
        folded.push(letter);
        length += letter.len_utf8();
    }
    folded + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(text: &str) -> Vec<Event> {
        read(format!("BEGIN:VCALENDAR\r\n{}\r\nEND:VCALENDAR\r\n", text.replace('\n', "\r\n")).as_bytes())
    }

    fn event(lines: &str) -> Event {
        let mut all = events(&format!("BEGIN:VEVENT\nUID:1\n{lines}\nEND:VEVENT"));
        assert_eq!(all.len(), 1, "{lines}");
        all.remove(0)
    }

    fn at(year: i64, month: u32, day: i64, minutes: i64) -> i64 {
        day_of(year, month, day) * DAY + minutes * 60
    }

    /// The starts in a year, as they are shown here.
    fn starts(event: &Event, year: i64, here: &Zone) -> Vec<i64> {
        let entries = event.entries(at(year, 1, 1, 0), at(year + 1, 1, 1, 0), here);
        entries.iter().map(|entry| entry.start).collect()
    }

    #[test]
    fn an_appointment_is_read() {
        let one = event(
            "SUMMARY;LANGUAGE=en:Lunch\\, then \\nco\n ffee \\; cake\nLOCATION:\"Café: Berlin\"\n\
             DTSTART;TZID=\"Europe/Berlin\":20261224T120000\nDURATION:PT1H30M\nBEGIN:VALARM\n\
             SUMMARY:not this\nDTSTART:20200101T000000Z\nEND:VALARM",
        );
        let bangkok = Zone::named("Asia/Bangkok").unwrap_or_default();
        let entries = one.entries(at(2026, 12, 24, 0), at(2026, 12, 25, 0), &bangkok);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Lunch, then  coffee ; cake");
        assert_eq!(entries[0].end - entries[0].start, 5400);
        if bangkok != Zone::default() {
            // Noon in the winter of Berlin is six hours later there.
            assert_eq!(entries[0].start, at(2026, 12, 24, 18 * 60));
        }
        assert!(entries[0].own.is_none() && !entries[0].all_day);
        assert!(entries[0].is_on(day_of(2026, 12, 24)) && !entries[0].is_on(day_of(2026, 12, 25)));
    }

    #[test]
    fn whole_days_stay_on_their_days() {
        let here = Zone::named("America/New_York").unwrap_or_default();
        let one = event("DTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102");
        let entries = one.entries(at(2027, 1, 1, 0), at(2027, 2, 1, 0), &here);
        assert_eq!((entries.len(), entries[0].start, entries[0].all_day), (1, at(2026, 12, 30, 0), true));
        let days = (29..=33).map(|day| entries[0].is_on(day_of(2026, 12, day))).collect::<Vec<_>>();
        assert_eq!(days, [false, true, true, true, false]);
        // Without an end it is one day.
        let one = event("DTSTART:20261230").entries(0, at(2030, 1, 1, 0), &here);
        assert_eq!(one[0].end - one[0].start, DAY);
    }

    #[test]
    fn what_repeats_leaves_out_what_was_moved() {
        let here = Zone::default();
        let all = events(
            "BEGIN:VEVENT\nUID:a\nDTSTART:20261207T090000Z\nDTEND:20261207T100000Z\nSUMMARY:Meeting\n\
             RRULE:FREQ=WEEKLY;UNTIL=20261228T090000Z\nEXDATE:20261214T090000Z\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20261221T090000Z\nDTSTART:20261222T150000Z\nSUMMARY:Moved\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:b\nDTSTART:20261201T090000Z\nSTATUS:CANCELLED\nEND:VEVENT",
        );
        let mut found: Vec<(i64, String)> = all
            .iter()
            .flat_map(|event| event.entries(at(2026, 12, 1, 0), at(2027, 1, 31, 0), &here))
            .map(|entry| ((entry.start - at(2026, 12, 0, 0)) / DAY, entry.title))
            .collect();
        found.sort();
        let wanted =
            [(7, "Meeting"), (22, "Moved"), (28, "Meeting")].map(|(day, title)| (day, title.to_string()));
        assert_eq!(found, wanted);
        // One day can be left out of something with a time too.
        let one = event("DTSTART:20261207T090000Z\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE;VALUE=DATE:20261208");
        assert_eq!(starts(&one, 2026, &here).len(), 2);
    }

    #[test]
    fn a_meeting_keeps_its_hour_when_the_clocks_change() {
        let Some(berlin) = Zone::named("Europe/Berlin") else { return };
        let one = event("DTSTART;TZID=W. Europe Standard Time:20270101T090000\nRRULE:FREQ=MONTHLY");
        let hours: Vec<i64> =
            starts(&one, 2027, &berlin).iter().map(|start| start.rem_euclid(DAY) / 3600).collect();
        assert_eq!(hours, [9; 12]);
        let seen: Vec<i64> =
            starts(&one, 2027, &Zone::default()).iter().map(|start| start.rem_euclid(DAY) / 3600).collect();
        assert_eq!(seen, [8, 8, 8, 7, 7, 7, 7, 7, 7, 7, 8, 8]);
        // The name of a program can stand before that of the zone. One that nobody knows is the clock here.
        assert!(zone("/freeassociation.sourceforge.net/Europe/Berlin") == Some(berlin));
        assert_eq!(zone("../../etc/passwd"), None);
        assert_eq!(event("DTSTART;TZID=Middle Earth:20270101T090000").start.clock, Clock::Here);
    }

    #[test]
    fn what_is_written_is_read_again() {
        let title = "ประชุมทีมใหญ่กับลูกค้า, ที่ชั้นสิบสอง; \\ and a title that is much longer than one line can be";
        let text = write("x@plumora", title, at(2026, 12, 24, 600), at(2026, 12, 24, 660), false);
        assert!(text.split("\r\n").all(|line| line.len() <= 75), "{text}");
        let one = &events(&text.replace("\r\n", "\n"))[0];
        assert_eq!((&one.title[..], &one.uid[..], one.length), (title, "x@plumora", 3600));
        assert_eq!(starts(one, 2026, &Zone::default()), [at(2026, 12, 24, 600)]);
        let text = write("y", "a\r\nEND:VEVENT", at(2026, 12, 24, 0), at(2026, 12, 25, 0), true);
        let days = events(&text.replace("\r\n", "\n"));
        assert_eq!((days.len(), days[0].start.is_day, &days[0].title[..]), (1, true, "a  END:VEVENT"));
    }

    #[test]
    fn no_file_breaks_it_or_keeps_it_busy() {
        let since = std::time::Instant::now();
        let try_file = |file: &[u8]| {
            let all = read(file);
            for event in &all {
                event.entries(at(2026, 12, 1, 0), at(2027, 1, 12, 0), &Zone::default());
            }
            all.len()
        };
        let whole = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:é\r\nSUMMARY;X=\"a:b\":ก\r\n ข\\\r\nDTSTART;TZID=Asia/Bangkok:20261224T120000\r\n\
                     DTEND;VALUE=DATE:20261225\r\nRRULE:FREQ=DAILY;BYDAY=MO\r\nEXDATE:20261224,x,\r\nEND:VEVENT\r\nEND:VCALENDAR";
        // Cut anywhere, and with every byte turned into another one.
        for end in 0..=whole.len() {
            try_file(&whole.as_bytes()[..end]);
            for byte in [0, b'\n', b':', b';', 0xff, b'9'] {
                let mut file = whole.as_bytes().to_vec();
                if let Some(place) = file.get_mut(end) {
                    *place = byte;
                }
                try_file(&file);
            }
        }
        assert_eq!(try_file(&b"BEGIN:VEVENT\n".repeat(1_000_000)), 0);
        assert_eq!(try_file(&b"END:VEVENT\n".repeat(1_000_000)), 0);
        assert_eq!(try_file(&[b"BEGIN:VEVENT\nSUMMARY:".as_slice(), &vec![b'x'; 20 << 20]].concat()), 0);
        // One line that goes on and on.
        assert_eq!(try_file(&[b"BEGIN:VEVENT\nSUMMARY:".as_slice(), &b"\n ".repeat(5 << 20)].concat()), 0);
        let busy = "BEGIN:VEVENT\nDTSTART:00010101T000000Z\nDTEND:99991231T000000Z\nRRULE:FREQ=DAILY;BYDAY=MO;COUNT=99999999\nEND:VEVENT\n";
        assert_eq!(try_file(busy.repeat(20).as_bytes()), 20);
        let many = "BEGIN:VEVENT\nDTSTART:20261224\nEND:VEVENT\n".repeat(30_000);
        assert_eq!(try_file(many.as_bytes()), MOST_EVENTS);
        for time in
            ["99999999", "00000101", "20261301", "2026122é", "20261224T", "20261224T250000", "T", "-0261224"]
        {
            assert_eq!(shown(time), None, "{time}");
        }
        for long in ["P99999999999999999999D", "PT", "P1H", "1D", "P1D2"] {
            assert!(duration(long).is_none_or(|length| length == 0), "{long}");
        }
        assert_eq!(duration("P9223372036854775807W"), Some(i64::MAX));
        assert!(since.elapsed().as_secs() < 60, "{:?}", since.elapsed());
    }

    #[test]
    fn the_last_one_stays_where_the_clock_is_ahead_of_greenwich() {
        let Some(bangkok) = Zone::named("Asia/Bangkok") else { return };
        let last = |lines: &str| starts(&event(lines), 2026, &bangkok).pop();
        let weekly = "DTSTART;TZID=Asia/Bangkok:20261207T090000\nRRULE:FREQ=WEEKLY;UNTIL=";
        assert_eq!(last(&format!("{weekly}20261228T020000Z")), Some(at(2026, 12, 28, 540)));
        assert_eq!(last(&format!("{weekly}20261228T015959Z")), Some(at(2026, 12, 21, 540)));
        let daily = "DTSTART;TZID=Asia/Bangkok:20261201T180000\nRRULE:FREQ=DAILY;UNTIL=20261210T165959Z";
        assert_eq!(last(daily), Some(at(2026, 12, 10, 1080)));
    }

    fn entry_of(text: &str, here: &Zone) -> Entry {
        read(text.as_bytes())[0].entries(-DAY, i64::from(u32::MAX), here).remove(0)
    }

    #[test]
    fn a_change_leaves_the_rest_as_it_is() {
        let here = Zone::named("Asia/Bangkok").unwrap_or_else(Zone::here);
        let text = "BEGIN:VCALENDAR\r\nX-OWN:1\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTAMP:20260101T000000Z\r\n\
            DTSTART:20260102T030000Z\r\nDURATION:PT1H\r\nSUMMARY;LANGUAGE=en:Tea\r\n with milk\r\n\
            SEQUENCE:4\r\nDESCRIPTION:long\r\n  and longer\r\nBEGIN:VALARM\r\nSUMMARY:ring\r\n\
            TRIGGER:-PT5M\r\nEND:VALARM\r\nX-COLOR:red\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let before = entry_of(text, &here);
        let draft = |title: &str, more: i64| Draft {
            title: title.to_string(),
            start: before.start + more,
            end: before.end + more,
            all_day: false,
        };
        let new = changed(text, Some("a"), &before, &draft("Coffee; black", 0), &here).unwrap();
        // The time was not touched, and is still written as somebody else has written it.
        for line in ["DURATION:PT1H\r\n", "SUMMARY:Coffee\\; black\r\n", "SEQUENCE:5\r\n", "X-COLOR:red\r\n"]
        {
            assert!(new.contains(line), "{line} in {new}");
        }
        assert!(new.contains("DESCRIPTION:long\r\n  and longer\r\nBEGIN:VALARM\r\nSUMMARY:ring\r\n"));
        assert!(new.starts_with("BEGIN:VCALENDAR\r\nX-OWN:1\r\n") && !new.contains("milk"));
        let later = changed(text, None, &before, &draft(&before.title, 3600), &here).unwrap();
        assert!(later.contains("SUMMARY;LANGUAGE=en:Tea\r\n with milk\r\n") && !later.contains("DURATION"));
        let after = entry_of(&later, &here);
        assert_eq!((after.start, after.end), (before.start + 3600, before.end + 3600));
    }

    #[test]
    fn only_a_simple_appointment_is_changed() {
        let here = Zone::here();
        let one = |uid: &str, more: &str| {
            let body = write(uid, "Tea", 0, 3600, false);
            body.replace("END:VEVENT", &format!("{more}END:VEVENT"))
        };
        let before = entry_of(&one("a", ""), &here);
        let draft = Draft { title: "Coffee".into(), start: before.start, end: before.end, all_day: false };
        let change = |text: &str, uid| changed(text, uid, &before, &draft, &here);
        let odd = [
            "RRULE:FREQ=DAILY\r\n",
            "RRULE:nonsense\r\n",
            "RDATE:19700102T000000Z\r\n",
            "ATTENDEE:mailto:b@a.example\r\n",
            "ORGANIZER:mailto:b@a.example\r\n",
            "RECURRENCE-ID:19700101T000000Z\r\n",
        ];
        for more in odd {
            assert_eq!(change(&one("a", more), Some("a")), None, "{more}");
        }
        let two = one("a", "") + &one("b", "");
        assert_eq!(change(&two, None), None);
        assert_eq!(change(&two, Some("c")), None);
        assert_eq!(change(&(one("a", "") + &one("a", "")), Some("a")), None);
        let new = change(&two, Some("a")).unwrap();
        assert!(new.contains("SUMMARY:Coffee") && new.ends_with(&one("b", "")));
    }
}
