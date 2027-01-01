//! Looks at the computer again and again, and says what happened in between.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use crate::process::{self, Process};
use crate::whole::{Counted, Whole, cores, disk, memory, network, whole};

/// How much something needs now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Need {
    /// Of all processors together, between 0 and 1.
    pub processor: f32,
    /// In bytes.
    pub memory: u64,
    /// Read and written in a second.
    pub disk: (u64, u64),
}

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub whole: Whole,
    /// By their numbers.
    pub all: Vec<(Process, Need)>,
}

pub struct Reader {
    place: PathBuf,
    system: PathBuf,
    page: u64,
    /// Whether it also asks each process what it moves to and from the disks.
    pub with_disks: bool,
    before: Option<(Instant, Counted, Known)>,
}

/// By their numbers and when they began.
type Known = HashMap<(u32, u64), Before>;

/// How long it had worked, and what it had read and written.
type Before = (u64, Option<(u64, u64)>);

impl Default for Reader {
    fn default() -> Self {
        Self::of("/proc".into(), "/sys".into())
    }
}

impl Reader {
    fn of(place: PathBuf, system: PathBuf) -> Self {
        Self { place, system, page: rustix::param::page_size() as u64, with_disks: true, before: None }
    }

    /// The first time it only knows how much memory is used.
    pub fn read(&mut self) -> Reading {
        let (time, counted) = (Instant::now(), self.count());
        let mut all: Vec<Process> = self.processes().collect();
        all.sort_by_key(|process| process.id);
        let known = |it: &Process| ((it.id, it.began), (it.ticks, it.disk));
        let next = all.iter().map(known).collect();
        let before = self.before.replace((time, counted.clone(), next));
        let (then, old, known) = before.unwrap_or_else(|| (time, counted.clone(), Known::new()));
        let seconds = time.duration_since(then).as_secs_f64();
        let ticks = |counted: &Counted| counted.cores.first().map_or(0, |all| all.1);
        let ticks = ticks(&counted).saturating_sub(ticks(&old));
        let need = |process: Process| {
            // One that is new has done all of it since then, but the first time that says nothing.
            let (worked, moved) = known.get(&(process.id, process.began)).copied().unwrap_or((0, Some((0, 0))));
            let mut need = Need { memory: process.memory, ..Need::default() };
            if ticks > 0 && seconds > 0.0 {
                need.processor = (process.ticks.saturating_sub(worked) as f32 / ticks as f32).min(1.0);
                if let (Some(now), Some(old)) = (process.disk, moved) {
                    let rate = |old: u64, new: u64| (new.saturating_sub(old) as f64 / seconds) as u64;
                    need.disk = (rate(old.0, now.0), rate(old.1, now.1));
                }
            }
            (process, need)
        };
        Reading { whole: whole(&old, &counted, seconds), all: all.into_iter().map(need).collect() }
    }

    fn processes(&self) -> impl Iterator<Item = Process> {
        let number = |entry: fs::DirEntry| entry.file_name().to_str()?.parse().ok();
        let numbers = fs::read_dir(&self.place).into_iter().flatten().flatten().filter_map(number);
        numbers.filter_map(|id: u32| process::read(&self.place.join(id.to_string()), id, (self.page, self.with_disks)))
    }

    fn count(&self) -> Counted {
        let text = |name: &str| fs::read_to_string(self.place.join(name)).unwrap_or_default();
        // Only what is a real device has this link: no part of a disk, no loop and no tunnel.
        let is_real = |kind: &str, name: &str| self.system.join(kind).join(name).join("device").exists();
        let (memory, swap) = memory(&text("meminfo"));
        Counted {
            cores: cores(&text("stat")),
            memory,
            swap,
            disk: disk(&text("diskstats"), &|name| is_real("block", name)),
            network: network(&text("net/dev"), &|name| is_real("class/net", name)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Reader;

    #[test]
    fn whoever_works_is_seen() {
        let mut reader = Reader::default();
        let own = std::process::id();
        let first = reader.read();
        let (process, need) = first.all.iter().find(|(process, _)| process.id == own).unwrap();
        assert!(process.memory > 0 && need.processor == 0.0 && !process.words.is_empty());
        assert!(process.file.contains("busy"), "{}", process.file);
        let end = Instant::now() + Duration::from_millis(400);
        while Instant::now() < end {
            std::hint::black_box(own);
        }
        let second = reader.read();
        let need = second.all.iter().find(|(process, _)| process.id == own).unwrap().1;
        assert!(need.processor > 0.0 && need.processor <= 1.0, "{need:?}");
        assert!(second.whole.processor > 0.0 && second.whole.memory.0 < second.whole.memory.1);
    }
}
