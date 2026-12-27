//! How often the person starts each program, and which ones are new. It stays on this computer.

use crate::shell::{keep, kept};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "programs";
const DAY: u64 = 86_400;
/// So long a program that nobody has started is new.
const NEW: u64 = 14 * DAY;
/// After so many days, a start counts half.
const HALF: f64 = 30.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Habit {
    /// How often it was started, where a start counts less with time.
    count: f64,
    /// When it was started last, and when it came. 0 is one that was there from the start.
    last: u64,
    came: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Habits {
    known: BTreeMap<String, Habit>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

impl Habit {
    /// What the starts still count.
    fn worth(&self, now: u64) -> f64 {
        let days = now.saturating_sub(self.last) as f64 / DAY as f64;
        self.count * 0.5_f64.powf(days / HALF)
    }
}

impl Habits {
    pub fn read() -> Self {
        Self::from_text(&kept(FILE).unwrap_or_default())
    }

    fn from_text(text: &str) -> Self {
        let line = |line: &str| {
            let mut parts = line.split('\t');
            let id = parts.next().filter(|id| !id.is_empty())?;
            let count = parts.next()?.parse::<f64>().ok().filter(|count| (0.0..1e9).contains(count))?;
            let (last, came) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            Some((id.to_string(), Habit { count, last, came }))
        };
        Self { known: text.lines().filter_map(line).collect() }
    }

    fn text(&self) -> String {
        let line = |(id, habit): (&String, &Habit)| {
            format!("{id}\t{:.2}\t{}\t{}\n", habit.count, habit.last, habit.came)
        };
        self.known.iter().map(line).collect()
    }

    pub fn keep(&self) {
        keep(FILE, &self.text());
    }

    /// Notes the programs that there are. Whether that has changed something.
    pub fn meet<'a>(&mut self, ids: impl Iterator<Item = &'a str>) -> bool {
        self.meet_at(ids, now())
    }

    fn meet_at<'a>(&mut self, ids: impl Iterator<Item = &'a str>, now: u64) -> bool {
        // The first time, all of them were there already.
        let came = if self.known.is_empty() { 0 } else { now };
        let before = self.known.len();
        for id in ids.filter(|id| !id.contains(['\t', '\n'])) {
            if !self.known.contains_key(id) {
                self.known.insert(id.to_string(), Habit { came, ..Default::default() });
            }
        }
        self.known.len() != before
    }

    pub fn start(&mut self, id: &str) {
        self.start_at(id, now());
    }

    fn start_at(&mut self, id: &str, now: u64) {
        if let Some(habit) = self.known.get_mut(id) {
            (habit.count, habit.last) = (habit.worth(now) + 1.0, now);
        }
    }

    /// Whether it came not long ago and was never started.
    pub fn is_new(&self, id: &str) -> bool {
        self.is_new_at(id, now())
    }

    fn is_new_at(&self, id: &str, now: u64) -> bool {
        let habit = self.known.get(id).copied().unwrap_or_default();
        habit.last == 0 && habit.came > 0 && now.saturating_sub(habit.came) < NEW
    }

    /// How much it is used. The one with the most comes first.
    pub fn worth(&self, id: &str) -> f64 {
        self.known.get(id).map_or(0.0, |habit| habit.worth(now()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_comes_later_is_new_until_it_is_started() {
        let mut habits = Habits::default();
        assert!(habits.meet_at(["a", "b"].into_iter(), 100 * DAY));
        assert!(!habits.meet_at(["a", "b"].into_iter(), 100 * DAY));
        assert!(!habits.is_new_at("a", 100 * DAY));
        assert!(habits.meet_at(["a", "b", "c", "d"].into_iter(), 101 * DAY));
        assert!(habits.is_new_at("c", 101 * DAY) && habits.is_new_at("d", 110 * DAY));
        habits.start_at("c", 102 * DAY);
        assert!(!habits.is_new_at("c", 102 * DAY) && !habits.is_new_at("d", 116 * DAY));
        assert!(!habits.is_new_at("never seen", 102 * DAY));
    }

    #[test]
    fn what_was_started_long_ago_counts_less() {
        let mut habits = Habits::default();
        habits.meet_at(["old", "new"].into_iter(), 0);
        for _ in 0..4 {
            habits.start_at("old", 10 * DAY);
        }
        habits.start_at("new", 100 * DAY);
        habits.start_at("new", 100 * DAY);
        let worth = |id: &str| habits.known[id].worth(100 * DAY);
        assert!(worth("new") > worth("old") && worth("old") > 0.0);
    }

    #[test]
    fn habits_are_read_as_they_were_written() {
        let mut habits = Habits::default();
        habits.meet_at(["org.a.b", "ไทย"].into_iter(), 5);
        habits.start_at("ไทย", 7);
        assert_eq!(Habits::from_text(&habits.text()), habits);
        for text in ["", "a", "a\tx\t1\t1", "a\tNaN\t1\t1", "a\t-1\t1\t1", "\t1\t1\t1", "a\t1\t1"] {
            assert_eq!(Habits::from_text(text), Habits::default(), "{text}");
        }
    }
}
