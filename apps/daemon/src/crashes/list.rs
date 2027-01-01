//! Which programs have ended by themselves, and when somebody has to hear of it.

use std::collections::{HashMap, VecDeque};

use plumora_base::clean_to;
use plumora_link::{Crash, Lines, line};

/// More are not kept. The oldest goes first.
const MOST: usize = 50;
/// After so many seconds without another crash it is news again.
const REST: i64 = 10 * 60;
/// How often one has to end until it is said that it does so again and again.
const AGAIN: u32 = 3;
/// More in a minute are not named one by one.
const IN_A_MINUTE: usize = 3;
/// Of a name and of a path that another program tells.
const LETTERS: usize = 120;
const PATH: usize = 400;

/// What somebody has to hear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Say {
    Nothing,
    One(Crash),
    /// It has ended so many times in a short while.
    Again(Crash, u32),
    Many,
}

#[derive(Default)]
pub struct List {
    /// The newest first.
    all: Vec<Crash>,
    /// By the program: how often it has ended lately, and when it was the last time.
    lately: HashMap<String, (u32, i64)>,
    /// When somebody has heard of one.
    told: VecDeque<i64>,
    /// Nobody hears of any until then.
    quiet: i64,
}

impl List {
    pub fn read(text: &str) -> Self {
        let mut all: Vec<Crash> = Vec::new();
        for line in text.lines() {
            // One that is broken costs nothing else.
            all.extend(Lines::default().read(format!("{line}\n").as_bytes()).unwrap_or_default());
        }
        all.truncate(MOST);
        Self { all, ..Self::default() }
    }

    pub fn write(&self) -> String {
        self.all.iter().map(line).collect()
    }

    pub fn all(&self) -> &[Crash] {
        &self.all
    }

    /// For so many seconds programs may end as they like.
    pub fn leave(&mut self, now: i64, long: i64) {
        self.quiet = now + long;
    }

    pub fn forget(&mut self, number: u32) -> bool {
        let before = self.all.len();
        self.all.retain(|one| one.number != number);
        self.all.len() < before
    }

    pub fn forget_all(&mut self) {
        self.all.clear();
    }

    /// Where the system has kept its memory.
    pub fn keep_record(&mut self, number: u32, record: String) {
        if let Some(one) = self.all.iter_mut().find(|one| one.number == number) {
            one.record = Some(record);
        }
    }

    /// The same program that ends in the same way again is not another one in the list.
    pub fn add(&mut self, mut crash: Crash) -> Say {
        let now = crash.time;
        if now < self.quiet {
            return Say::Nothing;
        }
        (crash.name, crash.program) = (clean_to(&crash.name, LETTERS), clean_to(&crash.program, LETTERS));
        crash.file = clean_to(&crash.file, PATH);
        let key = |one: &Crash| if one.program.is_empty() { one.file.clone() } else { one.program.clone() };
        let same = |one: &Crash| (key(one), one.how, one.is_part) == (key(&crash), crash.how, crash.is_part);
        (crash.number, crash.times) = match self.all.iter().position(same) {
            Some(place) => {
                let before = self.all.remove(place);
                (before.number, before.times.saturating_add(1))
            }
            None => (self.all.iter().map(|one| one.number).max().unwrap_or(0) + 1, 1),
        };
        self.all.insert(0, crash.clone());
        self.all.truncate(MOST);
        // The desktop starts its own parts again, so that there is nothing to do.
        if crash.is_part { Say::Nothing } else { self.say(crash, now) }
    }

    fn say(&mut self, crash: Crash, now: i64) -> Say {
        self.lately.retain(|_, (_, last)| (0..REST).contains(&(now - *last)));
        let who = if crash.program.is_empty() { &crash.file } else { &crash.program };
        let (count, last) = self.lately.entry(who.clone()).or_default();
        (*count, *last) = (*count + 1, now);
        let count = *count;
        if count != 1 && count != AGAIN {
            return Say::Nothing;
        }
        self.told.retain(|time| (0..60).contains(&(now - time)));
        self.told.push_back(now);
        match self.told.len() {
            told if told > IN_A_MINUTE + 1 => Say::Nothing,
            told if told > IN_A_MINUTE => Say::Many,
            _ if count == 1 => Say::One(crash),
            _ => Say::Again(crash, count),
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_link::{Crash, Ended};

    use super::{List, MOST, REST, Say};

    fn crash(program: &str, time: i64) -> Crash {
        Crash {
            number: 0,
            program: program.into(),
            name: program.into(),
            file: format!("/usr/bin/{program}"),
            process: 5,
            how: Ended::Signal(11),
            time,
            long: 1,
            times: 0,
            is_part: false,
            record: None,
        }
    }

    #[test]
    fn one_that_ends_again_and_again_is_told_twice() {
        let mut list = List::default();
        let said: Vec<Say> = (0..40).map(|second| list.add(crash("a", 1000 + second))).collect();
        assert!(matches!(&said[0], Say::One(one) if one.number == 1));
        assert!(matches!(&said[2], Say::Again(one, 3) if one.number == 1));
        assert_eq!(said.iter().filter(|said| **said != Say::Nothing).count(), 2);
        // It is one in the list, with the last time.
        assert_eq!(list.all().len(), 1);
        assert_eq!((list.all()[0].times, list.all()[0].time), (40, 1039));
        assert!(matches!(list.add(crash("a", 1039 + REST)), Say::One(_)));
    }

    #[test]
    fn many_at_once_are_one_news() {
        let mut list = List::default();
        let said: Vec<Say> = (0..9).map(|number| list.add(crash(&format!("p{number}"), 50))).collect();
        assert!(said[..3].iter().all(|said| matches!(said, Say::One(_))));
        assert_eq!((&said[3], &said[4], &said[8]), (&Say::Many, &Say::Nothing, &Say::Nothing));
        assert_eq!(list.all().len(), 9);
    }

    #[test]
    fn nobody_hears_of_parts_of_the_desktop_or_on_the_way_out() {
        let mut list = List::default();
        assert_eq!(list.add(Crash { is_part: true, ..crash("plumora-bar", 1) }), Say::Nothing);
        assert_eq!(list.all().len(), 1);
        list.leave(10, 30);
        assert_eq!(list.add(crash("a", 20)), Say::Nothing);
        assert_eq!(list.all().len(), 1);
        assert!(matches!(list.add(crash("a", 41)), Say::One(_)));
    }

    #[test]
    fn it_is_bound_and_comes_back_from_its_file() {
        let mut list = List::default();
        for number in 0..MOST as i64 + 9 {
            list.add(crash(&format!("p{number}"), number * 100));
        }
        assert_eq!(list.all().len(), MOST);
        let again = List::read(&(list.write() + "{broken\n"));
        assert_eq!(again.all(), list.all());
        assert!(list.forget(list.all()[0].number) && !list.forget(4000));
        assert_eq!(list.all().len(), MOST - 1);
        let long = list.add(Crash { name: "a\nb".repeat(900), ..crash("x", 99_999) });
        assert!(matches!(long, Say::One(one) if one.name.chars().count() <= 130 && !one.name.contains('\n')));
    }
}
