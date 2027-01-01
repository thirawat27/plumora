//! The events of a file, and when they take place.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use plumora_link::{Draft, EventId, Happening, Repeat};

use crate::rule::Rule;
use crate::text::{Part, unescaped};
use crate::times::{Long, Moment, Zones, instant};

/// Longer texts are cut when they are shown.
const LONGEST: usize = 300;
/// What nobody can read any more is not an event of people.
const MOST_DAYS: usize = 5000;
const DAY: i64 = 86_400;

/// When somebody has to be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Start(Long),
    End(Long),
    At(Timestamp),
}

/// One `VEVENT`.
#[derive(Clone, Debug)]
pub struct Event {
    pub start: Moment,
    long: Long,
    title: String,
    place: String,
    rule: Option<Rule>,
    pub repeats: Repeat,
    /// The days on which it does not take place, and those on which it does as well.
    without: Vec<Moment>,
    with: Vec<Moment>,
    pub triggers: Vec<Trigger>,
    is_canceled: bool,
}

/// All that has the same name: the event, and those times of it that somebody has changed alone.
#[derive(Clone, Debug)]
pub struct Series {
    pub uid: String,
    pub main: Option<Event>,
    changed: Vec<(Moment, Event)>,
}

/// One time that an event takes place.
#[derive(Clone, Copy, Debug)]
pub struct Turn<'a> {
    pub event: &'a Event,
    /// By its own clock.
    civil: DateTime,
    pub from: Timestamp,
    pub until: Timestamp,
}

impl Event {
    pub fn read(part: &Part, zones: &Zones) -> Option<Self> {
        let start = Moment::read(part.line("DTSTART")?, zones)?;
        let text = |name| {
            let text = part.line(name).map(|line| unescaped(&line.value)).unwrap_or_default();
            plumora_base::clean_to(&text, LONGEST)
        };
        let end = part.line("DTEND").and_then(|line| Moment::read(line, zones));
        let long = part.line("DURATION").and_then(|line| Long::read(&line.value));
        let long = match (end, long) {
            (Some(end), _) if start.is_day() => {
                let days = end.civil().date().duration_since(start.civil().date()).as_hours() / 24;
                Long { days: i32::try_from(days).unwrap_or(1), seconds: 0 }
            }
            (Some(end), _) => {
                let zone = TimeZone::UTC;
                let both = start.instant(&zone).zip(end.instant(&zone));
                let seconds = both.map_or(0, |(start, end)| end.duration_since(start).as_secs());
                Long { days: 0, seconds: seconds.max(0) }
            }
            (None, Some(long)) => long,
            (None, None) => Long::default(),
        };
        let long = if start.is_day() { Long { days: long.days.max(1), seconds: 0 } } else { long };
        let line = part.line("RRULE");
        let rule = line.and_then(|line| Rule::read(&line.value, zones));
        let is_more = part.lines("RRULE").count() > 1 || part.line("RDATE").is_some();
        let repeats = match (&rule, line) {
            (Some(rule), _) if !is_more => rule.repeat(&start),
            (None, None) if !is_more => Repeat::Never,
            _ => Repeat::Other,
        };
        let days = |name| {
            let lines = part.lines(name);
            let all = lines.flat_map(|line| line.value.split(',').map(move |value| (value, line.param("TZID"))));
            all.filter_map(|(value, zone)| Moment::read_value(value, zone, zones)).take(MOST_DAYS).collect()
        };
        Some(Self {
            long,
            title: text("SUMMARY"),
            place: text("LOCATION"),
            rule,
            repeats,
            without: days("EXDATE"),
            with: days("RDATE"),
            triggers: part.parts("VALARM").filter_map(|alarm| Trigger::read(alarm, zones)).take(20).collect(),
            is_canceled: part.line("STATUS").is_some_and(|line| line.value.trim().eq_ignore_ascii_case("CANCELLED")),
            start,
        })
    }

    fn turn(&self, civil: DateTime, here: &TimeZone) -> Option<Turn<'_>> {
        let moment = self.start.at(civil);
        let from = moment.instant(here)?;
        let until = self.long.after(&moment, here)?.max(from);
        Some(Turn { event: self, civil, from, until })
    }

    /// How it is when it begins then, by the clock here.
    pub fn turn_from(&self, begins: DateTime, here: &TimeZone) -> Option<Draft> {
        let turn = self.turn(self.start.told_here(begins, here).civil(), here)?;
        Some(turn.told(&EventId::default(), here).is).filter(|is| is.from == begins)
    }

    /// The first reminder that can be told as so many minutes.
    fn reminder(&self) -> Option<i32> {
        self.triggers.iter().find_map(|trigger| match trigger {
            Trigger::Start(long) => i32::try_from(-long.whole_seconds() / 60).ok(),
            _ => None,
        })
    }
}

impl Trigger {
    pub fn read(alarm: &Part, zones: &Zones) -> Option<Self> {
        // Whoever wants a mail gets it from the server.
        if alarm.line("ACTION").is_some_and(|line| line.value.trim().eq_ignore_ascii_case("EMAIL")) {
            return None;
        }
        let line = alarm.line("TRIGGER")?;
        if let Some(long) = Long::read(&line.value) {
            let is_end = line.param("RELATED").is_some_and(|of| of.eq_ignore_ascii_case("END"));
            return Some(if is_end { Self::End(long) } else { Self::Start(long) });
        }
        Moment::read(line, zones)?.instant(&TimeZone::UTC).map(Self::At)
    }

    pub fn time(self, turn: &Turn, here: &TimeZone) -> Option<Timestamp> {
        match self {
            // Days follow the clock of the event, also when that changes.
            Self::Start(long) => long.after(&turn.event.start.at(turn.civil), here),
            Self::End(long) => turn.until.checked_add(SignedDuration::from_secs(long.whole_seconds())).ok(),
            Self::At(time) => Some(time),
        }
    }

    /// How much later than the event begins somebody is told at the most.
    fn latest(self, event: &Event) -> i64 {
        match self {
            Self::Start(long) => long.whole_seconds(),
            Self::End(long) => long.whole_seconds() + event.long.whole_seconds(),
            Self::At(_) => 0,
        }
    }
}

impl Turn<'_> {
    pub fn told(&self, id: &EventId, here: &TimeZone) -> Happening {
        let event = self.event;
        let clock = |time: Timestamp| time.to_zoned_datetime(here.clone()).datetime();
        let is_whole = event.start.is_day();
        let from = if is_whole { self.civil } else { clock(self.from) };
        let until = if is_whole {
            from.checked_add(i64::from(event.long.days).days()).unwrap_or(from)
        } else {
            // On the day on which there is an hour twice, it can seem to end before it begins.
            clock(self.until).max(from)
        };
        let (title, reminder) = (event.title.clone(), event.reminder());
        let is = Draft { title, from, until, is_whole, repeats: event.repeats, reminder };
        Happening { event: id.clone(), place: event.place.clone(), is }
    }
}

impl Series {
    /// All of a file, in the order in which they stand there.
    pub fn read(calendar: &Part, here: &TimeZone) -> Vec<Self> {
        let zones = Zones::read(calendar, here);
        let mut all: Vec<Self> = Vec::new();
        let mut places = std::collections::HashMap::new();
        for part in calendar.parts("VEVENT") {
            let Some(event) = Event::read(part, &zones) else { continue };
            let uid = part.line("UID").map(|line| line.value.trim().to_string()).unwrap_or_default();
            let place = *places.entry(uid.clone()).or_insert(all.len());
            if place == all.len() {
                all.push(Self { uid, main: None, changed: Vec::new() });
            }
            let series = &mut all[place];
            match part.line("RECURRENCE-ID").and_then(|line| Moment::read(line, &zones)) {
                Some(moment) => series.changed.push((moment, event)),
                None => series.main = Some(event),
            }
        }
        all
    }

    /// Calls `each` with every time at which it takes place and that is not over before `from`, until that says that it is
    /// enough. Those that were changed alone come last.
    pub fn each<'a>(&'a self, from: Timestamp, here: &TimeZone, mut each: impl FnMut(Turn<'a>) -> bool) {
        if let Some(event) = self.main.as_ref().filter(|event| !event.is_canceled) {
            let is_out = |turn: &Turn| {
                let is_it = |moment: &Moment| match moment {
                    Moment::Day(day) => *day == turn.civil.date(),
                    other => other.instant(here) == Some(turn.from),
                };
                event.without.iter().chain(self.changed.iter().map(|(moment, _)| moment)).any(is_it)
            };
            let mut show = |civil| match event.turn(civil, here) {
                Some(turn) if turn.until < from || is_out(&turn) => true,
                Some(turn) => each(turn),
                None => false,
            };
            match &event.rule {
                Some(rule) => {
                    // A day more on both sides, wherever its clock stands.
                    let long = SignedDuration::from_secs(event.long.whole_seconds() + 2 * DAY);
                    let early = from.checked_sub(long).unwrap_or(Timestamp::MIN);
                    let early = early.to_zoned_datetime(TimeZone::UTC).datetime();
                    rule.each(&event.start, early, here, &mut show);
                }
                None => {
                    show(event.start.civil());
                }
            }
            for moment in &event.with {
                let civil = match moment {
                    Moment::Day(day) => day.to_datetime(event.start.civil().time()),
                    other => {
                        let Some(time) = other.instant(here) else { continue };
                        let clock = time.to_zoned_datetime(here.clone()).datetime();
                        event.start.told_here(clock, here).civil()
                    }
                };
                if civil != event.start.civil() {
                    show(civil);
                }
            }
        }
        for event in self.changed.iter().map(|(_, event)| event).filter(|event| !event.is_canceled) {
            if let Some(turn) = event.turn(event.start.civil(), here).filter(|turn| turn.until >= from) {
                each(turn);
            }
        }
    }

    /// All that takes place between two days.
    pub fn between(&self, (from, until): (Date, Date), here: &TimeZone, mut each: impl FnMut(Turn)) {
        let midnight = |day: Date| instant(Moment::Day(day).civil(), here);
        let (Some(from), Some(until)) = (midnight(from), midnight(until)) else { return };
        self.each(from, here, |turn| {
            let is_before = turn.from < until;
            // One that ends when the day begins is no part of it.
            if is_before && (turn.until > from || turn.from >= from) {
                each(turn);
            }
            is_before
        });
    }

    /// Calls `due` with every reminder after `seen` until `now`, and says when the next one is.
    pub fn reminders<'a>(
        &'a self,
        (seen, now): (Timestamp, Timestamp),
        here: &TimeZone,
        mut due: impl FnMut(Timestamp, Turn<'a>),
    ) -> Option<Timestamp> {
        let events = self.main.iter().chain(self.changed.iter().map(|(_, event)| event));
        let latest = events.flat_map(|event| event.triggers.iter().map(|it| it.latest(event))).max()?;
        let begin = seen.checked_sub(SignedDuration::from_secs(latest.max(0) + DAY)).unwrap_or(Timestamp::MIN);
        let mut next: Option<Timestamp> = None;
        self.each(begin, here, |turn| {
            // The next time cannot be reminded of before this one.
            let mut is_enough = !turn.event.triggers.is_empty();
            for time in turn.event.triggers.iter().filter_map(|trigger| trigger.time(&turn, here)) {
                if time > now {
                    next = Some(next.map_or(time, |next| next.min(time)));
                } else {
                    is_enough = false;
                    if time > seen {
                        due(time, turn);
                    }
                }
            }
            !is_enough
        });
        next
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use jiff::tz::TimeZone;
    use plumora_link::{EventId, Repeat};

    use super::Series;
    use crate::text::read;

    fn here() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    fn series(events: &str) -> Vec<Series> {
        let text = format!("BEGIN:VCALENDAR\n{events}\nEND:VCALENDAR\n");
        Series::read(&read(text.as_bytes()).unwrap(), &here())
    }

    fn event(lines: &str) -> String {
        format!("BEGIN:VEVENT\nUID:a\n{lines}\nEND:VEVENT\n")
    }

    fn told(all: &[Series], from: jiff::civil::Date, until: jiff::civil::Date) -> Vec<String> {
        let mut told = Vec::new();
        for series in all {
            series.between((from, until), &here(), |turn| {
                let is = turn.told(&EventId::default(), &here()).is;
                told.push(format!("{} {} {}", is.title, is.from.strftime("%m%dT%H%M"), is.until.strftime("%m%dT%H%M")));
            });
        }
        told
    }

    #[test]
    fn whole_days_end_before_the_next_one() {
        let all = series(&event("SUMMARY:Fair\\, big\nDTSTART;VALUE=DATE:20270327\nDTEND;VALUE=DATE:20270329"));
        assert_eq!(told(&all, date(2027, 3, 28), date(2027, 3, 29)), ["Fair, big 0327T0000 0329T0000"]);
        assert!(told(&all, date(2027, 3, 29), date(2027, 3, 30)).is_empty());
        assert!(told(&all, date(2027, 3, 26), date(2027, 3, 27)).is_empty());
        let one = series(&event("DTSTART:20270327"));
        assert_eq!(told(&one, date(2027, 3, 1), date(2027, 4, 1)), [" 0327T0000 0328T0000"]);
    }

    #[test]
    fn an_event_over_midnight_is_on_both_days() {
        let all = series(&event("SUMMARY:Night\nDTSTART:20270327T230000\nDURATION:PT4H"));
        // In this night the clocks go forward.
        for (from, until) in [(27, 28), (28, 29)] {
            let days = (date(2027, 3, from), date(2027, 3, until));
            assert_eq!(told(&all, days.0, days.1), ["Night 0327T2300 0328T0400"]);
        }
        let ends = series(&event("DTSTART:20270327T230000\nDTEND:20270328T000000"));
        assert!(told(&ends, date(2027, 3, 28), date(2027, 3, 29)).is_empty());
    }

    #[test]
    fn one_time_can_be_left_out_or_be_another() {
        let text = event(
            "SUMMARY:Team\nDTSTART;TZID=Asia/Bangkok:20270301T150000\nDURATION:PT1H\n\
            RRULE:FREQ=DAILY;COUNT=5\nEXDATE;TZID=Asia/Bangkok:20270302T150000,20270309T150000\n\
            RDATE;TZID=Asia/Bangkok:20270320T150000",
        ) + &event(
            "SUMMARY:Moved\nRECURRENCE-ID;TZID=Asia/Bangkok:20270303T150000\n\
                DTSTART;TZID=Asia/Bangkok:20270304T180000\nDURATION:PT1H",
        ) + &event("RECURRENCE-ID:20270304T080000Z\nDTSTART:20270304T080000Z\nSTATUS:CANCELLED");
        let all = series(&text);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].main.as_ref().unwrap().repeats, Repeat::Other);
        let wanted = [
            "Team 0301T0900 0301T1000",
            "Team 0305T0900 0305T1000",
            "Team 0320T0900 0320T1000",
            "Moved 0304T1200 0304T1300",
        ];
        assert_eq!(told(&all, date(2027, 3, 1), date(2027, 4, 1)), wanted);
    }

    #[test]
    fn reminders_come_once_and_the_next_one_is_known() {
        let alarm = |trigger| format!("BEGIN:VALARM\nACTION:DISPLAY\n{trigger}\nEND:VALARM");
        let text = event(&format!(
            "SUMMARY:Pills\nDTSTART:20270327T080000\nDTEND:20270327T081500\nRRULE:FREQ=DAILY\n{}\n{}\n{}",
            alarm("TRIGGER:-PT15M"),
            alarm("TRIGGER;RELATED=END:PT0S"),
            "BEGIN:VALARM\nACTION:EMAIL\nTRIGGER:-P1D\nEND:VALARM"
        ));
        let all = series(&text);
        let time = |text: &str| text.parse::<jiff::Timestamp>().unwrap();
        let look = |seen, now| {
            let mut due = Vec::new();
            let next = all[0].reminders((time(seen), time(now)), &here(), |time, _| due.push(time.to_string()));
            (due, next.unwrap().to_string())
        };
        let (due, next) = look("2027-03-27T06:45:00Z", "2027-03-27T07:14:59Z");
        assert_eq!((due.len(), next.as_str()), (0, "2027-03-27T07:15:00Z"));
        // The computer slept for two nights, and in the first one the clocks went forward.
        let (due, next) = look("2027-03-27T07:15:00Z", "2027-03-29T05:50:00Z");
        assert_eq!(due, ["2027-03-28T05:45:00Z", "2027-03-28T06:15:00Z", "2027-03-29T05:45:00Z"]);
        assert_eq!(next, "2027-03-29T06:15:00Z");
        // Years later it is as quick.
        let (due, _) = look("2057-03-01T06:45:00Z", "2057-03-02T06:45:00Z");
        assert_eq!(due.len(), 2);
    }

    #[test]
    fn a_reminder_of_a_whole_day_can_come_at_nine() {
        let text = event("DTSTART;VALUE=DATE:20270329\nBEGIN:VALARM\nTRIGGER:-PT15H\nEND:VALARM");
        let all = series(&text);
        let time = |text: &str| text.parse::<jiff::Timestamp>().unwrap();
        let next = all[0].reminders((time("2027-03-01T00:00:00Z"), time("2027-03-01T00:00:00Z")), &here(), |_, _| ());
        assert_eq!(next, Some(time("2027-03-28T07:00:00Z")));
        all[0].between((date(2027, 3, 29), date(2027, 3, 30)), &here(), |turn| {
            assert_eq!(turn.told(&EventId::default(), &here()).is.reminder, Some(15 * 60));
        });
    }
}
