//! When alarms ring, and which of them ring now. Nothing here waits or looks at a clock.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use plumora_settings::{Alarm, TUNES, Tune};

/// One that comes later than this was missed: whoever sleeps through it does not want to be woken an hour later.
const LATE: SignedDuration = SignedDuration::from_mins(10);
/// Nobody wants to hear of what was long ago.
const OLDEST: SignedDuration = SignedDuration::from_hours(7 * 24);
/// A clock that is set right goes back a little, and nothing rings again. More than this is another time.
const SET_BACK: SignedDuration = SignedDuration::from_mins(10);

/// One that has begun to ring, and that nobody has stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rung {
    /// By this it is known in the notices.
    pub number: u32,
    pub hour: i8,
    pub minute: i8,
    pub name: String,
    pub tune: Tune,
    /// When it has begun, or when it rings again.
    pub since: Timestamp,
    pub is_later: bool,
}

/// What a look has found.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    /// These ring from now on.
    pub rings: Vec<Rung>,
    /// Nobody was there. By their times and names.
    pub missed: Vec<(DateTime, String)>,
    /// The places of those that ring only once and have done that.
    pub spent: Vec<usize>,
}

/// It is kept in a file, so that an alarm rings also after the daemon has crashed.
#[derive(Debug, Default, PartialEq)]
pub struct Turns {
    /// Until then everything has rung.
    seen: Option<Timestamp>,
    pub all: Vec<Rung>,
    last: u32,
}

impl Turns {
    /// Lines such as `rings 1798700000 07:30 bells Work`. What cannot be read is left out.
    pub fn read(text: &str) -> Self {
        let mut turns = Self::default();
        for line in text.lines() {
            let mut words = line.splitn(5, ' ');
            let mut next = || words.next().unwrap_or_default();
            let (what, time) = (next(), next().parse().ok().and_then(|time| Timestamp::from_second(time).ok()));
            let Some(time) = time else { continue };
            match what {
                "seen" => turns.seen = Some(time),
                "rings" | "later" => {
                    let (clock, tune, name) = (next(), next(), next());
                    let Some(alarm) = Alarm::read(&format!("{clock} {tune} = {name}")) else { continue };
                    turns.add(&alarm, time, what == "later");
                }
                _ => {}
            }
        }
        turns
    }

    pub fn write(&self) -> String {
        let seen = self.seen.map(|seen| format!("seen {}\n", seen.as_second())).unwrap_or_default();
        let line = |rung: &Rung| {
            let tune = TUNES.iter().find(|(_, tune)| *tune == rung.tune).unwrap_or(&TUNES[0]).0;
            let (what, since) = (if rung.is_later { "later" } else { "rings" }, rung.since.as_second());
            format!("{what} {since} {:02}:{:02} {tune} {}\n", rung.hour, rung.minute, rung.name)
        };
        seen + &self.all.iter().map(line).collect::<String>()
    }

    fn add(&mut self, alarm: &Alarm, since: Timestamp, is_later: bool) -> Rung {
        self.last += 1;
        let Alarm { hour, minute, tune, .. } = *alarm;
        let rung = Rung { number: self.last, hour, minute, name: alarm.name.clone(), tune, since, is_later };
        self.all.push(rung.clone());
        rung
    }

    /// Those that ring now, the last one first.
    pub fn ringing(&self) -> impl Iterator<Item = &Rung> {
        self.all.iter().rev().filter(|rung| !rung.is_later)
    }

    /// After the start: what rang before goes on, unless that is long ago.
    pub fn go_on(&mut self, now: Timestamp, here: &TimeZone) -> Found {
        let mut found = Found::default();
        self.all.retain(|rung| {
            let is_late = !rung.is_later && now.duration_since(rung.since) > LATE;
            if is_late {
                found.missed.push((rung.since.to_zoned_datetime(here.clone()).datetime(), rung.name.clone()));
            } else if !rung.is_later {
                found.rings.push(rung.clone());
            }
            !is_late
        });
        found
    }

    /// Takes all that was to ring since the last look.
    pub fn look(&mut self, alarms: &[Alarm], now: Timestamp, here: &TimeZone) -> Found {
        let oldest = now.checked_sub(OLDEST).unwrap_or(now);
        let seen = self.seen.map_or(now, |seen| seen.max(oldest));
        let seen = if seen.duration_since(now) > SET_BACK { now } else { seen };
        self.seen = Some(seen.max(now));
        let mut found = Found::default();
        let mut later = Vec::new();
        self.all.retain(|rung| {
            let is_due = rung.is_later && rung.since <= now;
            if is_due {
                later.push(rung.clone());
            }
            !is_due
        });
        let clock = |time: Timestamp| time.to_zoned_datetime(here.clone()).datetime();
        for (place, alarm) in alarms.iter().enumerate() {
            // Only the last time counts: nobody has to hear of the same one for each day.
            let Some(time) = last(alarm, seen, now, here) else { continue };
            if alarm.is_once() {
                found.spent.push(place);
            }
            if now.duration_since(time) > LATE {
                found.missed.push((clock(time), alarm.name.clone()));
            } else {
                found.rings.push(self.add(alarm, now, false));
            }
        }
        for rung in later {
            if now.duration_since(rung.since) > LATE {
                found.missed.push((clock(rung.since), rung.name));
            } else {
                let rung = Rung { since: now, is_later: false, ..rung };
                self.all.push(rung.clone());
                found.rings.push(rung);
            }
        }
        found.missed.sort();
        found
    }

    /// When the next look is due.
    pub fn next(&self, alarms: &[Alarm], now: Timestamp, here: &TimeZone) -> Option<Timestamp> {
        let seen = self.seen.map_or(now, |seen| seen.max(now));
        let later = self.all.iter().filter(|rung| rung.is_later).map(|rung| rung.since);
        alarms.iter().filter_map(|alarm| next(alarm, seen, here)).chain(later).min()
    }

    /// Without a number it is all that ring now. The numbers of those that it was about.
    pub fn stop(&mut self, number: Option<u32>) -> Vec<u32> {
        let is_it = |rung: &Rung| !rung.is_later && number.is_none_or(|number| number == rung.number);
        let gone = self.all.extract_if(.., |rung| is_it(rung));
        gone.map(|rung| rung.number).collect()
    }

    /// They ring again then.
    pub fn later(&mut self, number: Option<u32>, then: Timestamp) -> Vec<u32> {
        let is_it = |rung: &&mut Rung| !rung.is_later && number.is_none_or(|number| number == rung.number);
        let all = self.all.iter_mut().filter(is_it).map(|rung| {
            (rung.since, rung.is_later) = (then, true);
            rung.number
        });
        all.collect()
    }
}

fn rings_on(alarm: &Alarm, day: Date) -> bool {
    let is_date = alarm.date.is_some_and(|date| date == (day.year(), day.month(), day.day()));
    let place = usize::from(day.weekday().to_monday_zero_offset().unsigned_abs());
    !alarm.is_off && if alarm.is_once() { is_date } else { alarm.days[place] }
}

/// When the clock shows its time on that day. If it never does, it is the next time that it shows.
fn on(alarm: &Alarm, day: Date, here: &TimeZone) -> Option<Timestamp> {
    let time = Time::new(alarm.hour, alarm.minute, 0, 0).ok()?;
    Some(day.to_datetime(time).to_zoned_datetime(here.clone()).ok()?.timestamp())
}

fn last(alarm: &Alarm, seen: Timestamp, now: Timestamp, here: &TimeZone) -> Option<Timestamp> {
    let (first, mut day) = (day_of(seen, here), day_of(now, here));
    while day >= first {
        let time = on(alarm, day, here).filter(|time| *time > seen && *time <= now);
        if let Some(time) = time.filter(|_| rings_on(alarm, day)) {
            return Some(time);
        }
        day = day.yesterday().ok()?;
    }
    None
}

fn next(alarm: &Alarm, after: Timestamp, here: &TimeZone) -> Option<Timestamp> {
    if let Some((year, month, day)) = alarm.date.filter(|_| alarm.is_once() && !alarm.is_off) {
        return on(alarm, Date::new(year, month, day).ok()?, here).filter(|time| *time > after);
    }
    let mut day = day_of(after, here);
    for _ in 0..8 {
        if let Some(time) = on(alarm, day, here).filter(|time| *time > after && rings_on(alarm, day)) {
            return Some(time);
        }
        day = day.tomorrow().ok()?;
    }
    None
}

/// The day on which one that rings once does that, if nobody has said it.
pub fn date_of(alarm: &Alarm, now: Timestamp, here: &TimeZone) -> Option<(i16, i8, i8)> {
    let today = day_of(now, here);
    let day = if on(alarm, today, here)? > now { today } else { today.tomorrow().ok()? };
    Some((day.year(), day.month(), day.day()))
}

fn day_of(time: Timestamp, here: &TimeZone) -> Date {
    time.to_zoned_datetime(here.clone()).date()
}

#[cfg(test)]
mod tests {
    use jiff::tz::TimeZone;
    use jiff::{SignedDuration, Timestamp};
    use plumora_settings::Alarm;

    use super::{Turns, date_of};

    fn here() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    /// By the clock here.
    fn at(text: &str) -> Timestamp {
        text.parse::<jiff::civil::DateTime>().unwrap().to_zoned_datetime(here()).unwrap().timestamp()
    }

    fn alarms(lines: &[&str]) -> Vec<Alarm> {
        lines.iter().map(|line| Alarm::read(line).unwrap()).collect()
    }

    #[test]
    fn it_rings_on_its_days_at_its_hour() {
        let all = alarms(&["07:30 mon tue wed thu fri = Work", "09:00 sat off"]);
        let mut turns = Turns::default();
        // A Friday evening.
        assert_eq!(turns.look(&all, at("2027-03-26T20:00"), &here()), super::Found::default());
        // The clocks go forward in between, and it still rings at half past seven.
        let next = turns.next(&all, at("2027-03-26T20:00"), &here());
        assert_eq!(next, Some(at("2027-03-29T07:30")));
        assert!(turns.look(&all, at("2027-03-29T07:29:59"), &here()).rings.is_empty());
        let found = turns.look(&all, at("2027-03-29T07:30"), &here());
        assert_eq!((found.rings.len(), found.rings[0].name.as_str(), found.spent.len()), (1, "Work", 0));
        assert!(turns.look(&all, at("2027-03-29T07:30:05"), &here()).rings.is_empty());
        // The clock was a little too fast.
        assert!(turns.look(&all, at("2027-03-29T07:29:58"), &here()).rings.is_empty());
        assert!(turns.look(&all, at("2027-03-29T07:30:01"), &here()).rings.is_empty());
        assert_eq!(turns.next(&all, at("2027-03-29T07:30"), &here()), Some(at("2027-03-30T07:30")));
    }

    #[test]
    fn what_was_missed_is_said_once() {
        let all = alarms(&["07:30 mon tue wed thu fri = Work", "12:00 2027-03-24 = Bake", "08:35 fri = Bus"]);
        let mut turns = Turns::default();
        turns.look(&all, at("2027-03-22T20:00"), &here());
        let found = turns.look(&all, at("2027-03-26T08:40"), &here());
        let missed: Vec<String> = found.missed.iter().map(|(time, name)| format!("{time} {name}")).collect();
        assert_eq!(missed, ["2027-03-24T12:00:00 Bake", "2027-03-26T07:30:00 Work"]);
        // That one is only a little late.
        assert_eq!((found.rings.len(), found.rings[0].name.as_str(), found.spent), (1, "Bus", vec![1]));
        assert!(turns.look(&all, at("2027-03-26T08:41"), &here()).missed.is_empty());
    }

    #[test]
    fn it_can_ring_again_later_also_after_a_new_start() {
        let all = alarms(&["07:30 fri beeps = Up and out"]);
        let mut turns = Turns::default();
        turns.look(&all, at("2027-03-26T07:00"), &here());
        let number = turns.look(&all, at("2027-03-26T07:30"), &here()).rings[0].number;
        assert_eq!(turns.stop(Some(number + 1)), [0; 0]);
        // The daemon has crashed while it rang.
        let mut turns = Turns::read(&turns.write());
        assert_eq!(turns.go_on(at("2027-03-26T07:31"), &here()).rings.len(), 1);
        assert_eq!(turns.later(None, at("2027-03-26T07:41")).len(), 1);
        assert_eq!((turns.ringing().count(), turns.later(None, at("2027-03-26T07:50")).len()), (0, 0));
        let again = Turns::read(&turns.write());
        assert_eq!(again, turns);
        assert_eq!(turns.go_on(at("2027-03-26T07:32"), &here()), super::Found::default());
        assert_eq!(turns.next(&all, at("2027-03-26T07:32"), &here()), Some(at("2027-03-26T07:41")));
        let found = turns.look(&all, at("2027-03-26T07:41"), &here());
        assert_eq!((found.rings.len(), found.rings[0].name.as_str()), (1, "Up and out"));
        // Nobody was there for an hour, and then it started anew.
        assert_eq!(Turns::read(&turns.write()).go_on(at("2027-03-26T08:51"), &here()).missed.len(), 1);
        assert_eq!((turns.stop(None).len(), turns.all.len()), (1, 0));
    }

    #[test]
    fn one_that_rings_once_gets_its_day() {
        let once = &alarms(&["07:30"])[0];
        assert_eq!(date_of(once, at("2027-03-26T07:29"), &here()), Some((2027, 3, 26)));
        assert_eq!(date_of(once, at("2027-03-26T07:30"), &here()), Some((2027, 3, 27)));
        // At half past two there is no such time in this night, and an hour later there is.
        let night = alarms(&["02:30 sun"]);
        let next = Turns::default().next(&night, at("2027-03-27T12:00"), &here());
        assert_eq!(next, Some(at("2027-03-28T01:59:59") + SignedDuration::from_secs(1801)));
    }

    #[test]
    fn a_broken_file_does_no_harm() {
        let text = "seen x\nrings 5\nlater 7 99:99 bells a\nrings 1798700000 07:30 bells \nwhat 1\n";
        assert_eq!(Turns::read(text).all.len(), 1);
    }
}
