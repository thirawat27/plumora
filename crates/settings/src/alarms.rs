//! Alarms: a time, the days on which it comes again, a sound and a name.

use toml_edit::Value;

use crate::kinds::{Kind, Number};
use crate::setting::Setting;

/// All of them.
pub static ALARMS: Setting<Alarms> = Setting { name: "alarms.all", kind: Alarms };

/// After how many minutes one rings again when somebody wants to sleep a little longer.
pub static ALARM_LATER: Setting<Number> =
    Setting { name: "alarms.later", kind: Number { usual: 10, least: 1, most: 60 } };

/// More alarms than this are a mistake.
const MOST: usize = 100;
/// Letters in a name.
const LONGEST: usize = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tune {
    #[default]
    Bells,
    /// Notes that go up.
    Morning,
    /// The one that nobody sleeps through.
    Beeps,
    Silent,
}

pub const TUNES: [(&str, Tune); 4] =
    [("bells", Tune::Bells), ("morning", Tune::Morning), ("beeps", Tune::Beeps), ("silent", Tune::Silent)];

/// From Monday on, as in the lines.
pub const WEEK: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Alarm {
    pub hour: i8,
    pub minute: i8,
    /// On which days of the week it rings, from Monday on. Without any it rings once.
    pub days: [bool; 7],
    /// The year, the month and the day of one that rings once. The daemon finds it when nobody has said it.
    pub date: Option<(i16, i8, i8)>,
    pub tune: Tune,
    pub is_off: bool,
    pub name: String,
}

impl Alarm {
    /// Nothing for a time that no clock shows.
    pub fn at(hour: i8, minute: i8, name: &str) -> Option<Self> {
        let is_right = (0..24).contains(&hour) && (0..60).contains(&minute);
        let name = plumora_base::clean_to(name, LONGEST);
        is_right.then(|| Self { hour, minute, name, ..Self::default() })
    }

    pub fn is_once(&self) -> bool {
        self.days == [false; 7]
    }

    /// A line such as `07:30 mon fri beeps = Work`.
    pub fn read(line: &str) -> Option<Self> {
        let (words, name) = line.split_once('=').unwrap_or((line, ""));
        let mut words = words.split_whitespace();
        let (hour, minute) = words.next()?.split_once(':')?;
        let mut alarm = Self::at(number(hour)?, number(minute)?, name)?;
        for word in words {
            if let Some(day) = WEEK.iter().position(|day| *day == word) {
                alarm.days[day] = true;
            } else if let Some((_, tune)) = TUNES.into_iter().find(|(name, _)| *name == word) {
                alarm.tune = tune;
            } else if word == "off" {
                alarm.is_off = true;
            } else {
                alarm.date = Some(date(word)?);
            }
        }
        // Then the days count.
        alarm.date = alarm.date.filter(|_| alarm.is_once());
        Some(alarm)
    }

    pub fn write(&self) -> String {
        let mut line = format!("{:02}:{:02}", self.hour, self.minute);
        let mut add = |word: &str| {
            line.push(' ');
            line += word;
        };
        WEEK.iter().zip(self.days).filter(|(_, is)| *is).for_each(|(day, _)| add(day));
        if let Some((year, month, day)) = self.date.filter(|_| self.is_once()) {
            add(&format!("{year:04}-{month:02}-{day:02}"));
        }
        if self.tune != Tune::default() {
            add(TUNES.iter().find(|(_, tune)| *tune == self.tune).unwrap_or(&TUNES[0]).0);
        }
        if self.is_off {
            add("off");
        }
        if self.name.is_empty() { line } else { format!("{line} = {}", self.name) }
    }
}

/// Without a sign in front of it.
fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.bytes().all(|sign| sign.is_ascii_digit()).then(|| text.parse().ok()).flatten()
}

fn date(word: &str) -> Option<(i16, i8, i8)> {
    let mut parts = word.split('-');
    let date = (number(parts.next()?)?, number(parts.next()?)?, number(parts.next()?)?);
    let is_right = parts.next().is_none() && (1..=12).contains(&date.1) && (1..=31).contains(&date.2);
    is_right.then_some(date)
}

/// Puts a new one into the list by its time. The same one that is there already is only switched on again. Whether there
/// was room for it.
pub fn keep_alarm(all: &mut Vec<Alarm>, new: Alarm) -> bool {
    let key = |alarm: &Alarm| (alarm.hour, alarm.minute, alarm.days, alarm.name.clone());
    if let Some(known) = all.iter_mut().find(|known| key(known) == key(&new)) {
        *known = new;
        return true;
    }
    if all.len() >= MOST {
        // One that has rung for the only time makes room.
        let Some(spent) = all.iter().position(|known| known.is_once() && known.is_off) else { return false };
        all.remove(spent);
    }
    let place = all.partition_point(|known| (known.hour, known.minute) <= (new.hour, new.minute));
    all.insert(place, new);
    true
}

/// Lines such as `07:30 mon tue wed thu fri = Work`.
pub struct Alarms;

impl Kind for Alarms {
    type Is = Vec<Alarm>;

    fn usual(&self) -> Self::Is {
        Vec::new()
    }

    fn read(&self, value: &Value) -> Option<Self::Is> {
        let lines = value.as_array().filter(|lines| lines.len() <= MOST)?;
        lines.iter().map(|line| Alarm::read(line.as_str()?)).collect()
    }

    fn write(&self, is: &Self::Is) -> Value {
        is.iter().map(Alarm::write).collect::<toml_edit::Array>().into()
    }

    fn typed(&self, word: &str) -> Option<Self::Is> {
        self.read(&word.parse().ok()?)
    }

    fn allowed(&self) -> String {
        "a list of times with days, a sound and a name, such as [\"07:30 mon tue wed thu fri bells = Work\"]".into()
    }
}

#[cfg(test)]
mod tests {
    use super::{Alarm, Alarms, MOST, Tune, keep_alarm};
    use crate::kinds::Kind;

    #[test]
    fn an_alarm_is_read_as_it_is_written() {
        for line in ["07:30", "00:00 mon sun = a = b", "23:59 2027-01-03 beeps off = เที่ยวบิน", "06:00 sat silent"]
        {
            assert_eq!(Alarm::read(line).map(|alarm| alarm.write()).as_deref(), Some(line));
        }
        let all = Alarms.typed("[\"7:5 fri bells mon=Work\", \"08:00 = \\\"x\\\"\"]").unwrap();
        assert_eq!((all[0].write().as_str(), all[1].name.as_str()), ("07:05 mon fri = Work", "\"x\""));
        assert_eq!(Alarms.typed(&Alarms.write(&all).to_string()), Some(all));
        for wrong in ["", "24:00", "7", "7:60", "07:30 someday", "07:30 2027-13-01", "-1:30", "+7:30", "= Work"] {
            assert_eq!(Alarm::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_same_alarm_is_there_once() {
        let mut all = Vec::new();
        let at = |hour, name| Alarm::at(hour, 0, name).unwrap();
        for new in [at(9, "b"), at(7, "a"), Alarm { is_off: true, ..at(8, "c") }, at(8, "c"), at(9, "d")] {
            assert!(keep_alarm(&mut all, new));
        }
        let names: Vec<_> = all.iter().map(|alarm| alarm.name.as_str()).collect();
        assert_eq!((names, all[1].is_off, all[0].tune), (vec!["a", "c", "b", "d"], false, Tune::Bells));
        // One that has rung makes room, and nothing else does.
        all.extend((all.len()..MOST).map(|_| at(10, "x")));
        assert!(!keep_alarm(&mut all, at(11, "e")));
        all[1].is_off = true;
        assert!(keep_alarm(&mut all, at(11, "e")) && all.len() == MOST && all[1].name == "b");
    }
}
