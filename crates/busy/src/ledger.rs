//! What each program has needed since a moment, added up, also of processes that have ended by now.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::time::Duration;

use plumora_programs::Program;
use rustix::param::clock_ticks_per_second;

use crate::process::Process;
use crate::reader::Reading;
use crate::work::{Of, begins_programs, works};

/// What a program has needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spent {
    pub of: Of,
    /// So long it has worked. With several cores it can be more than has gone by.
    pub processor: Duration,
    /// The most that it had at once, in bytes.
    pub memory: u64,
    /// Read and written.
    pub disk: (u64, u64),
}

/// Has to look now and then. What begins and ends between two looks is counted with what began it, if that waits for it. The
/// desktop waits for programs, too, and there it is missing.
pub struct Ledger {
    /// In ticks since the computer was started. What began earlier counts only from the first look on.
    since: u64,
    known: HashMap<(u32, u64), Known>,
    sums: BTreeMap<Of, Sum>,
    /// What is known to belong to a program, whatever it is called, with all that it begins.
    roots: HashMap<u32, String>,
}

#[derive(Clone, Copy, Default)]
struct Known {
    parent: u32,
    amount: Amount,
    /// What was counted of children that have ended, before this one has heard of it.
    owed: Amount,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Amount {
    ticks: u64,
    disk: (u64, u64),
}

#[derive(Default)]
struct Sum {
    amount: Amount,
    memory: u64,
}

impl Amount {
    /// The kernel adds to the disk of a process that of the children for which it has waited. `is_root` is one that begins
    /// the programs of a person and has not needed what they have needed.
    fn of(process: &Process, is_root: bool) -> Self {
        let waited = if is_root { 0 } else { process.waited };
        Self { ticks: process.ticks + waited, disk: process.disk.unwrap_or_default() }
    }

    fn with(self, other: Self, both: impl Fn(u64, u64) -> u64) -> Self {
        let disk = (both(self.disk.0, other.disk.0), both(self.disk.1, other.disk.1));
        Self { ticks: both(self.ticks, other.ticks), disk }
    }
}

impl Ledger {
    /// Counts from so long ago on.
    pub fn new(ago: Duration) -> Self {
        let running = fs::read_to_string("/proc/uptime").unwrap_or_default();
        let running: f64 = running.split(' ').next().and_then(|text| text.parse().ok()).unwrap_or_default();
        let since = (running - ago.as_secs_f64()).max(0.0) * clock_ticks_per_second() as f64;
        Self::since(since as u64)
    }

    fn since(since: u64) -> Self {
        Self { since, known: HashMap::new(), sums: BTreeMap::new(), roots: HashMap::new() }
    }

    /// The process with this number is this program.
    pub fn know(&mut self, process: u32, program: &str) {
        self.roots.insert(process, program.into());
    }

    fn root_of(&self, process: u32, parents: &HashMap<u32, u32>) -> Option<Of> {
        let mut at = process;
        // The numbers can have changed while they were read, and then it could go round.
        for _ in 0..if self.roots.is_empty() { 0 } else { 64 } {
            if let Some(program) = self.roots.get(&at) {
                return Some(Of::Program(program.clone()));
            }
            at = *parents.get(&at)?;
        }
        None
    }

    pub fn add(&mut self, reading: &Reading, programs: &[Program], user: u32) {
        let works = works(reading, programs, user);
        let whose: HashMap<u32, &Of> =
            works.iter().flat_map(|work| work.all.iter().map(|id| (*id, &work.of))).collect();
        let parents = reading.all.iter().map(|(process, _)| (process.id, process.parent)).collect();
        let is_first = self.known.is_empty();
        let key = |process: &Process| (process.id, process.began);
        let mut before = std::mem::take(&mut self.known);
        let mut now = HashMap::with_capacity(reading.all.len());
        let here: Vec<(&Process, Option<Known>)> =
            reading.all.iter().map(|(process, _)| (process, before.remove(&key(process)))).collect();
        // Those that are left have ended. Whoever waits for a child gets all that it has needed, and most of that is
        // counted already.
        let mut gone: HashMap<u32, Amount> = HashMap::new();
        for known in before.values() {
            let amount = gone.entry(known.parent).or_default();
            *amount = amount.with(known.amount, u64::saturating_add);
        }
        for (process, known) in here {
            let root = self.root_of(process.id, &parents);
            let of = root.as_ref().unwrap_or(whose[&process.id]);
            let is_root = matches!(of, Of::Desktop | Of::System) || begins_programs(process);
            let amount = Amount::of(process, is_root);
            let known = known.unwrap_or_else(|| {
                // The computer may have run for days before.
                let is_old = process.began < self.since || (is_first && *of == Of::System);
                Known { amount: if is_old { amount } else { Amount::default() }, ..Known::default() }
            });
            let mut owed = gone.get(&process.id).copied().unwrap_or_default().with(known.owed, u64::saturating_add);
            if is_root {
                owed.ticks = 0;
            }
            let more = amount.with(known.amount, u64::saturating_sub);
            let left = owed.with(more, u64::saturating_sub);
            now.insert(key(process), Known { parent: process.parent, amount, owed: left });
            let sum = self.sums.entry(of.clone()).or_default();
            sum.amount = sum.amount.with(more.with(owed, u64::saturating_sub), u64::saturating_add);
        }
        for work in works {
            let sum = self.sums.entry(work.of).or_default();
            sum.memory = sum.memory.max(work.need.memory);
        }
        self.known = now;
    }

    /// Those that have worked the most come first.
    pub fn all(&self) -> Vec<Spent> {
        let hertz = clock_ticks_per_second().max(1);
        let of = |(of, sum): (&Of, &Sum)| Spent {
            of: of.clone(),
            processor: Duration::from_millis(sum.amount.ticks * 1000 / hertz),
            memory: sum.memory,
            disk: sum.amount.disk,
        };
        let mut all: Vec<Spent> = self.sums.iter().map(of).collect();
        all.sort_by(|one, other| other.processor.cmp(&one.processor).then_with(|| one.of.cmp(&other.of)));
        all
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Ledger, Of, Spent, clock_ticks_per_second};
    use crate::process::Process;
    use crate::reader::{Need, Reading};

    fn process(id: u32, parent: u32, name: &str, ticks: u64, waited: u64) -> Process {
        let (name, began) = (name.to_string(), u64::from(id));
        Process { id, parent, user: 7, name, began, ticks, waited, disk: Some((ticks, 0)), ..Process::default() }
    }

    fn look(ledger: &mut Ledger, all: &[Process]) -> Vec<(String, u64)> {
        let need = Need { memory: 5, ..Need::default() };
        let all = all.iter().map(|process| (process.clone(), need)).collect();
        ledger.add(&Reading { all, ..Reading::default() }, &[], 7);
        let ticks = |time: Duration| time.as_millis() as u64 * clock_ticks_per_second() / 1000;
        let of = |spent: Spent| match spent.of {
            Of::Other(name) => (name, ticks(spent.processor)),
            of => (format!("{of:?}"), ticks(spent.processor)),
        };
        ledger.all().into_iter().map(of).collect()
    }

    #[test]
    fn what_has_ended_still_counts() {
        let mut ledger = Ledger::since(10);
        // The first began before, so that what it has needed until now does not count.
        let shell = |ticks, waited| process(5, 1, "term", ticks, waited);
        assert_eq!(look(&mut ledger, &[shell(900, 50)]), [("term".into(), 0)]);
        let all = look(&mut ledger, &[shell(901, 50), process(20, 1, "other", 300, 0)]);
        assert_eq!(all, [("other".into(), 300), ("term".into(), 1)]);
        let all = look(&mut ledger, &[shell(903, 50)]);
        assert_eq!(all, [("other".into(), 300), ("term".into(), 3)]);
    }

    #[test]
    fn a_child_counts_once() {
        let mut ledger = Ledger::since(1);
        let make = |ticks, waited| process(5, 1, "make", ticks, waited);
        assert_eq!(look(&mut ledger, &[make(10, 0), process(6, 5, "cc", 100, 0)]), [("make".into(), 110)]);
        // It has ended, and nobody has waited for it yet.
        assert_eq!(look(&mut ledger, &[make(10, 0)]), [("make".into(), 110)]);
        // Now somebody has: it has worked a little more in the end, and another one came and went in between.
        assert_eq!(look(&mut ledger, &[make(10, 100 + 20 + 40)]), [("make".into(), 170)]);
        assert_eq!(look(&mut ledger, &[make(11, 160)]), [("make".into(), 171)]);
    }

    #[test]
    fn the_desktop_has_not_done_what_its_programs_did() {
        let mut ledger = Ledger::since(1);
        let bar = |ticks, waited| process(5, 1, "plumora-bar", ticks, waited);
        look(&mut ledger, &[bar(10, 0), process(6, 5, "game", 500, 0)]);
        let all = look(&mut ledger, &[bar(12, 700)]);
        assert_eq!(all, [("game".into(), 500), ("Desktop".into(), 12)]);
    }

    #[test]
    fn whoever_has_begun_it_knows_what_it_is() {
        let mut ledger = Ledger::since(1);
        ledger.know(5, "cloud");
        let all = look(
            &mut ledger,
            &[process(5, 1, "sh", 10, 0), process(6, 5, "sleep", 2, 0), process(7, 1, "sleep", 1, 0)],
        );
        assert_eq!(all[..2], [("Program(\"cloud\")".into(), 12), ("sleep".into(), 1)]);
    }

    #[test]
    fn this_process_is_counted() {
        let mut ledger = Ledger::new(Duration::from_secs(3600));
        let user = rustix::process::getuid().as_raw();
        ledger.add(&crate::Reader::default().read(), &[], user);
        assert!(ledger.all().iter().any(|spent| spent.memory > 0));
    }
}
