//! Counts how long somebody looks at the screen. The time comes from outside, so that a day can pass in a test.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use jiff::civil::Date;
use plumora_base::clean_to;
use plumora_link::Usage;

/// Nobody has touched anything for so long: then nobody is there, and was not there in this time.
pub const AWAY: Duration = Duration::from_secs(120);
/// So long away is a break.
pub const REST: Duration = Duration::from_secs(5 * 60);
/// Names come from programs.
const LONGEST: usize = 200;
const MOST: usize = 500;

/// A moment, by the clock that stands still while the computer sleeps, and by the one that does not.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub used: Instant,
    pub whole: SystemTime,
    pub day: Date,
}

pub struct Count {
    last: Moment,
    is_away: bool,
    /// By the clock that does not stand still.
    away_since: SystemTime,
    whole: Duration,
    programs: HashMap<String, Duration>,
    program: String,
    /// Since the last break.
    unbroken: Duration,
    /// How much of it had passed when somebody was told.
    told: Duration,
}

impl Count {
    pub fn new(now: Moment) -> Self {
        Self {
            last: now,
            is_away: false,
            away_since: now.whole,
            whole: Duration::ZERO,
            programs: HashMap::new(),
            program: String::new(),
            unbroken: Duration::ZERO,
            told: Duration::ZERO,
        }
    }

    pub fn is_away(&self) -> bool {
        self.is_away
    }

    /// Counts until now. Says whether there was a break, because the computer slept.
    pub fn go_on(&mut self, now: Moment) -> bool {
        let used = now.used.saturating_duration_since(self.last.used);
        let whole = now.whole.duration_since(self.last.whole).unwrap_or_default();
        if now.day != self.last.day {
            self.whole = Duration::ZERO;
            self.programs.clear();
        }
        self.last = now;
        if self.is_away {
            return false;
        }
        self.add(used);
        let has_slept = whole.saturating_sub(used) >= REST;
        if has_slept {
            self.rest();
        }
        has_slept
    }

    /// Nobody was there for [`AWAY`].
    pub fn leave(&mut self, now: Moment) {
        self.go_on(now);
        if self.is_away {
            return;
        }
        self.is_away = true;
        self.away_since = now.whole.checked_sub(AWAY).unwrap_or(now.whole);
        self.whole = self.whole.saturating_sub(AWAY);
        self.unbroken = self.unbroken.saturating_sub(AWAY);
        if let Some(program) = self.programs.get_mut(&self.program) {
            *program = program.saturating_sub(AWAY);
        }
    }

    /// Says whether that was a break.
    pub fn come(&mut self, now: Moment) -> bool {
        self.go_on(now);
        let was_away = std::mem::take(&mut self.is_away);
        let is_rest = was_away && now.whole.duration_since(self.away_since).is_ok_and(|away| away >= REST);
        if is_rest {
            self.rest();
        }
        is_rest
    }

    /// From now on it is this program. Nothing if there is none, or none can be seen.
    pub fn with(&mut self, program: &str, now: Moment) {
        self.go_on(now);
        self.program = clean_to(program, LONGEST);
    }

    /// Whether it is time for a break after so many minutes without one. It says so once, and again after as many.
    pub fn is_long(&mut self, minutes: u32) -> bool {
        let most = Duration::from_secs(u64::from(minutes) * 60);
        let is_long = !self.is_away && !most.is_zero() && self.unbroken.saturating_sub(self.told) >= most;
        if is_long {
            self.told = self.unbroken;
        }
        is_long
    }

    fn rest(&mut self) {
        (self.unbroken, self.told) = (Duration::ZERO, Duration::ZERO);
    }

    fn add(&mut self, time: Duration) {
        self.whole += time;
        self.unbroken += time;
        if self.program.is_empty() {
            return;
        }
        let has_room = self.programs.len() < MOST;
        if let Some(program) = self.programs.get_mut(&self.program) {
            *program += time;
        } else if has_room {
            self.programs.insert(self.program.clone(), time);
        }
    }

    /// Forgets the day, but not since when somebody has worked.
    pub fn forget(&mut self) {
        self.whole = Duration::ZERO;
        self.programs.clear();
    }

    pub fn usage(&self) -> Usage {
        let seconds = |time: &Duration| u32::try_from(time.as_secs()).unwrap_or(u32::MAX);
        let mut programs: Vec<_> = self.programs.iter().map(|(name, time)| (name.clone(), seconds(time))).collect();
        programs.sort_by(|one, other| other.1.cmp(&one.1).then_with(|| one.0.cmp(&other.0)));
        Usage { whole: seconds(&self.whole), programs }
    }

    /// The day with all of its seconds, and then a line for each program.
    pub fn write(&self) -> String {
        let usage = self.usage();
        let mut text = format!("{} {}\n", self.last.day, usage.whole);
        for (name, seconds) in usage.programs {
            text.push_str(&format!("{seconds} {name}\n"));
        }
        text
    }

    /// Goes on with what was written on the same day.
    pub fn read(&mut self, text: &str) {
        let mut lines = text.lines();
        let Some((day, whole)) = lines.next().and_then(|line| line.split_once(' ')) else { return };
        if day.parse::<Date>().ok() != Some(self.last.day) {
            return;
        }
        // A day has no more than that.
        let seconds = |text: &str| text.parse().map(|seconds: u64| Duration::from_secs(seconds.min(86_400))).ok();
        self.whole += seconds(whole).unwrap_or_default();
        for (time, name) in lines.filter_map(|line| line.split_once(' ')).take(MOST) {
            if let Some(time) = seconds(time) {
                *self.programs.entry(clean_to(name, LONGEST)).or_default() += time;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant, SystemTime};

    use jiff::civil::date;

    use super::{Count, Moment};

    /// A clock that somebody moves.
    struct Clock(Moment);

    impl Clock {
        fn new() -> Self {
            Self(Moment { used: Instant::now(), whole: SystemTime::now(), day: date(2026, 12, 31) })
        }

        fn after(&mut self, minutes: u64) -> Moment {
            let time = Duration::from_secs(60 * minutes);
            (self.0.used, self.0.whole) = (self.0.used + time, self.0.whole + time);
            self.0
        }

        fn sleep(&mut self, minutes: u64) -> Moment {
            self.0.whole += Duration::from_secs(60 * minutes);
            self.0
        }
    }

    #[test]
    fn the_time_belongs_to_the_program_that_is_used() {
        let mut clock = Clock::new();
        let mut count = Count::new(clock.0);
        count.with("org.a.Mail", clock.after(1));
        count.with("firefox", clock.after(10));
        count.with("org.a.Mail", clock.after(20));
        count.with("", clock.after(5));
        count.go_on(clock.after(3));
        let usage = count.usage();
        assert_eq!(usage.whole, 39 * 60);
        assert_eq!(usage.programs, [("firefox".to_string(), 20 * 60), ("org.a.Mail".to_string(), 15 * 60)]);
    }

    #[test]
    fn who_is_away_does_not_look_at_the_screen() {
        let mut clock = Clock::new();
        let mut count = Count::new(clock.0);
        count.with("firefox", clock.after(0));
        // For the last two of these ten minutes nobody was there.
        count.leave(clock.after(10));
        assert!(count.is_away());
        count.go_on(clock.after(60));
        assert!(count.come(clock.after(1)));
        count.go_on(clock.after(4));
        assert_eq!((count.usage().whole, count.usage().programs[0].1), (12 * 60, 12 * 60));
    }

    #[test]
    fn a_break_is_due_once_after_so_many_minutes() {
        let mut clock = Clock::new();
        let mut count = Count::new(clock.0);
        count.go_on(clock.after(49));
        assert!(!count.is_long(50) && !count.is_long(0));
        count.go_on(clock.after(1));
        assert!(count.is_long(50) && !count.is_long(50));
        count.go_on(clock.after(49));
        assert!(!count.is_long(50));
        count.go_on(clock.after(1));
        assert!(count.is_long(50));
        // Three minutes for a tea are none: two until it is seen, and one more.
        count.leave(clock.after(2));
        assert!(!count.come(clock.after(1)));
        count.go_on(clock.after(50));
        assert!(count.is_long(50));
        count.leave(clock.after(2));
        assert!(count.come(clock.after(3)));
        count.go_on(clock.after(49));
        assert!(!count.is_long(50));
    }

    #[test]
    fn a_computer_that_sleeps_is_not_looked_at() {
        let mut clock = Clock::new();
        let mut count = Count::new(clock.0);
        count.go_on(clock.after(40));
        assert!(count.go_on(clock.sleep(30)));
        count.go_on(clock.after(20));
        assert!(!count.is_long(50));
        assert_eq!(count.usage().whole, 60 * 60);
    }

    #[test]
    fn it_goes_on_after_a_crash_and_begins_again_every_day() {
        let mut clock = Clock::new();
        let mut count = Count::new(clock.0);
        count.with("fire fox", clock.after(0));
        count.go_on(clock.after(5));
        let text = count.write();
        assert_eq!(text, "2026-12-31 300\n300 fire fox\n");
        let mut other = Count::new(clock.0);
        other.read(&text);
        assert_eq!(other.usage(), count.usage());
        clock.0.day = date(2027, 1, 1);
        other.go_on(clock.after(1));
        assert_eq!(other.usage().whole, 60);
        for wrong in ["", "x", "2026-12-30 300\n300 x", "2027-01-01 x\n\n7\nx y"] {
            let mut other = Count::new(clock.0);
            other.read(wrong);
            assert_eq!(other.usage().whole, 0, "{wrong}");
        }
    }
}
