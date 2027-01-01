//! On which processors a process may run. The kernel forgets it when the process ends.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::{fs, io};

use rustix::io::Errno;
use rustix::process::{Pid, getuid};
use rustix::thread::{CpuSet, sched_getaffinity, sched_setaffinity};

use crate::process::Process;

/// A program can begin new threads while the others are told. Nobody does that for ever.
const ROUNDS: usize = 20;

/// The numbers of those that work now, as the kernel counts them.
pub fn processors() -> Vec<usize> {
    let text = fs::read_to_string("/sys/devices/system/cpu/online").unwrap_or_default();
    let all = numbers(&text);
    if !all.is_empty() {
        return all;
    }
    // A box may not show it. Then those of this process are all that it can know.
    sched_getaffinity(None).map(|set| of_set(&set)).unwrap_or_default()
}

/// As it is when nobody has chosen any, also for those that come later.
pub fn every_processor() -> BTreeSet<usize> {
    (0..CpuSet::MAX_CPU).collect()
}

/// Whether the kernel lets this person choose for it.
pub fn is_ours(process: &Process) -> bool {
    let user = getuid();
    user.is_root() || user.as_raw() == process.user
}

/// Those on which it may run. Nothing if it has ended.
pub fn allowed(process: &Process) -> Option<BTreeSet<usize>> {
    let set = sched_getaffinity(Some(pid(process.id).ok()?)).ok()?;
    process.is_there().then(|| of_set(&set).into_iter().collect())
}

/// From now on it runs only on these, with all of its threads, and so does all that it starts. One that has ended already
/// is no failure.
pub fn allow(process: &Process, only: &BTreeSet<usize>) -> io::Result<()> {
    let mut set = CpuSet::new();
    only.iter().filter(|number| **number < CpuSet::MAX_CPU).for_each(|number| set.set(*number));
    if set.count() == 0 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    each_thread(process, |thread| sched_setaffinity(Some(thread), &set))
}

/// Does this with every thread, also with those that begin in the meantime.
pub(crate) fn each_thread(process: &Process, does: impl Fn(Pid) -> Result<(), Errno>) -> io::Result<()> {
    let tasks = Path::new("/proc").join(process.id.to_string()).join("task");
    let mut told = HashSet::new();
    for _ in 0..ROUNDS {
        // Another one can have got its number.
        if !process.is_there() {
            return Ok(());
        }
        let Ok(all) = fs::read_dir(&tasks) else { return Ok(()) };
        let all = all.flatten().filter_map(|task| task.file_name().to_str()?.parse::<u32>().ok());
        let new: Vec<u32> = all.filter(|task| told.insert(*task)).collect();
        if new.is_empty() {
            break;
        }
        for task in new {
            match does(pid(task)?) {
                Ok(()) | Err(Errno::SRCH) => {}
                Err(error) => return Err(error.into()),
            }
        }
    }
    Ok(())
}

pub(crate) fn pid(number: u32) -> io::Result<Pid> {
    let id = i32::try_from(number).ok().and_then(Pid::from_raw);
    id.ok_or_else(|| io::ErrorKind::InvalidInput.into())
}

fn of_set(set: &CpuSet) -> Vec<usize> {
    (0..CpuSet::MAX_CPU).filter(|number| set.is_set(*number)).collect()
}

/// `0-3,6`.
fn numbers(text: &str) -> Vec<usize> {
    let of = |part: &str| {
        let (first, last) = part.split_once('-').unwrap_or((part, part));
        Some(first.parse().ok()?..=last.parse::<usize>().ok()?.min(CpuSet::MAX_CPU - 1))
    };
    text.trim().split(',').filter_map(of).flatten().collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::process::Command;

    use super::{allow, allowed, every_processor, is_ours, numbers, processors};
    use crate::Reader;

    #[test]
    fn the_kernel_writes_them_in_rows() {
        assert_eq!((numbers("0-3,6\n"), numbers("0"), numbers("")), (vec![0, 1, 2, 3, 6], vec![0], vec![]));
    }

    #[test]
    fn a_process_stays_where_it_may_run() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let found = Reader::default().read().all.into_iter().find(|(it, _)| it.id == child.id()).unwrap().0;
        let all = allowed(&found).unwrap();
        assert!(!all.is_empty() && processors().len() >= all.len());
        let last = BTreeSet::from([*all.last().unwrap()]);
        let mut other = found.clone();
        other.began += 1;
        // That one is not there any more, and nothing happens to whoever has its number.
        allow(&other, &last).unwrap();
        assert_eq!((allowed(&other), allowed(&found)), (None, Some(all.clone())));
        allow(&found, &last).unwrap();
        assert_eq!(allowed(&found), Some(last));
        allow(&found, &every_processor()).unwrap();
        assert!(allowed(&found).unwrap().is_superset(&all) && is_ours(&found));
        assert!(allow(&found, &BTreeSet::new()).is_err());
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(allowed(&found), None);
    }

    #[test]
    fn all_threads_are_told() {
        // The program with the tests has several.
        let own = Reader::default().read().all.into_iter().find(|(it, _)| it.id == std::process::id()).unwrap().0;
        let all = allowed(&own).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel::<()>();
        let waits = std::thread::spawn(move || {
            let _ = receiver.recv();
            rustix::thread::sched_getaffinity(None).unwrap().count() as usize
        });
        let first = BTreeSet::from([*all.first().unwrap()]);
        allow(&own, &first).unwrap();
        sender.send(()).unwrap();
        let count = waits.join().unwrap();
        allow(&own, &all).unwrap();
        assert_eq!(count, 1);
    }
}
