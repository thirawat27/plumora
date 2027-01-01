//! Ends something: it is asked first, and only when it does not answer can somebody end it at once.

use std::collections::HashSet;
use std::io;
use std::time::{Duration, Instant};

use plumora_busy::{How, Look, Process, end};

use crate::rows::{Key, processes_of};

/// So long it can save what is open.
const PATIENCE: Duration = Duration::from_secs(5);

pub struct Ending {
    pub key: Key,
    pub name: String,
    since: Instant,
    pub failed: Option<String>,
}

impl Ending {
    pub fn ask(look: &Look, key: &Key, name: &str) -> Self {
        let failed = heads(&processes_of(look, key)).into_iter().try_for_each(|process| end(process, How::Asks));
        Self::now(key, name, failed)
    }

    pub fn at_once(look: &Look, key: &Key, name: &str) -> Self {
        let failed = processes_of(look, key).into_iter().try_for_each(|process| end(process, How::AtOnce));
        Self::now(key, name, failed)
    }

    fn now(key: &Key, name: &str, failed: io::Result<()>) -> Self {
        let failed = failed.err().map(|error| error.to_string());
        Self { key: key.clone(), name: name.into(), since: Instant::now(), failed }
    }

    pub fn is_over(&self, look: &Look) -> bool {
        self.failed.is_none() && processes_of(look, &self.key).is_empty()
    }

    /// Nobody has to wait for it any longer.
    pub fn is_deaf(&self) -> bool {
        self.failed.is_none() && self.since.elapsed() > PATIENCE
    }
}

/// Those that have started the others. They end them in order, and a browser that loses one of its parts instead would
/// think that it had crashed.
pub fn heads<'a>(all: &[&'a Process]) -> Vec<&'a Process> {
    let numbers: HashSet<u32> = all.iter().map(|process| process.id).collect();
    all.iter().filter(|process| !numbers.contains(&process.parent)).copied().collect()
}

#[cfg(test)]
mod tests {
    use plumora_busy::Process;

    use super::heads;

    #[test]
    fn only_the_first_ones_are_asked() {
        let of = |id, parent| Process { id, parent, ..Process::default() };
        let all = [of(5, 1), of(6, 5), of(7, 6), of(9, 2)];
        let ids: Vec<u32> = heads(&all.iter().collect::<Vec<_>>()).iter().map(|process| process.id).collect();
        assert_eq!(ids, [5, 9]);
    }
}
