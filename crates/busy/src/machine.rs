//! Everything about the computer that only somebody wants to know who asks for it.

use std::path::PathBuf;
use std::time::Instant;

use crate::allowed::processors;
use crate::cards::{Card, cards};
use crate::chip::{Chip, chip};
use crate::disks::{self, Disk, Filled, disks, filled};
use crate::links::{self, Link, links};
use crate::small::text;
use crate::store::{Store, store};

/// What is not known is missing, and never a zero.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    pub chip: Chip,
    pub store: Option<Store>,
    pub disks: Vec<Disk>,
    pub filled: Vec<Filled>,
    pub links: Vec<Link>,
    pub cards: Vec<Card>,
}

/// Looks again and again, because most of it is only counted.
pub struct Machines {
    processes: PathBuf,
    system: PathBuf,
    before: Option<(Instant, disks::Counted, links::Counted)>,
}

impl Default for Machines {
    fn default() -> Self {
        Self { processes: "/proc".into(), system: "/sys".into(), before: None }
    }
}

impl Machines {
    pub fn read(&mut self) -> Machine {
        let of = |name: &str| text(&self.processes.join(name)).unwrap_or_default();
        // Only what is a real device has this link: no part of a disk, and nothing that is made of others.
        let is_whole = |name: &str| self.system.join("block").join(name).join("device").exists();
        let now = Instant::now();
        let (moved, sent) = (disks::counted(&of("diskstats"), &is_whole), links::counted(&of("net/dev")));
        let (then, old_moved, old_sent) =
            self.before.take().unwrap_or_else(|| (now, Default::default(), Default::default()));
        let seconds = now.duration_since(then).as_secs_f64();
        let machine = Machine {
            chip: chip(&self.processes, &self.system, &processors()),
            store: store(&self.processes, &self.system),
            disks: disks(&self.system, &old_moved, &moved, seconds),
            filled: filled(&of("self/mounts")),
            links: links(&self.system, &old_sent, &sent, seconds),
            cards: cards(&self.system),
        };
        self.before = Some((now, moved, sent));
        machine
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use super::{Machine, Machines};

    #[test]
    fn this_computer_tells_something() {
        let mut machines = Machines::default();
        let first = machines.read();
        assert!(first.store.is_some_and(|store| store.used + store.cache + store.free == store.all));
        assert!(first.disks.iter().all(|disk| disk.moved.is_none() && disk.busy.is_none()));
        thread::sleep(Duration::from_millis(30));
        let second = machines.read();
        assert!(second.chip.uptime.is_some() && second.chip.load.is_some());
        assert!(second.disks.iter().all(|disk| disk.moved.is_some()));
        assert!(second.links.iter().all(|link| link.moved.is_some()));
    }

    #[test]
    fn one_that_tells_nothing_is_empty() {
        let mut machines = Machines { processes: "/nowhere".into(), system: "/nowhere".into(), before: None };
        assert_eq!(machines.read(), Machine::default());
    }
}
