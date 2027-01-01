//! Which processes come first when there is more to do than the processor can.

use std::{fs, io};

use rustix::process::{Resource, getrlimit, setpriority_process};

use crate::allowed::each_thread;
use crate::process::Process;

/// The lowest number, and so the first place, that this person may give. Without a right for it that is 0 at best, and
/// whoever has been put back stays there.
pub fn first_allowed() -> i32 {
    if may_all() {
        return -20;
    }
    // The kernel counts this one from 1 to 40, and 0 is nobody.
    getrlimit(Resource::Nice).current.map_or(-20, |most| 20 - most.min(40) as i32)
}

/// Root has this right, but not everywhere, such as in a container.
fn may_all() -> bool {
    fs::read_to_string("/proc/self/status").is_ok_and(|text| has_right(&text))
}

fn has_right(status: &str) -> bool {
    /// `CAP_SYS_NICE`.
    const RIGHT: u32 = 23;
    let rights = status.lines().find_map(|line| line.strip_prefix("CapEff:"));
    rights.and_then(|rights| u64::from_str_radix(rights.trim(), 16).ok()).is_some_and(|rights| rights >> RIGHT & 1 == 1)
}

/// Whether it may have this place, if it has that one now.
pub fn can_rank(now: i32, wanted: i32, first: i32) -> bool {
    wanted >= now || wanted >= first
}

/// From now on it has this place, with all of its threads, and so does all that it starts. One that has ended already is no
/// failure.
pub fn rank(process: &Process, nice: i32) -> io::Result<()> {
    each_thread(process, |thread| setpriority_process(Some(thread), nice.clamp(-20, 19)))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::{can_rank, first_allowed, has_right, rank};
    use crate::Reader;

    #[test]
    fn only_some_may_come_first() {
        assert!(can_rank(0, 10, 20) && can_rank(10, 10, 20) && !can_rank(10, 0, 20));
        assert!(can_rank(10, 0, 0) && !can_rank(0, -5, 0) && can_rank(0, -5, -20));
    }

    #[test]
    fn root_in_a_container_may_not_do_all() {
        assert!(has_right("Name:\tx\nCapEff:\t000001ffffffffff\n"));
        assert!(!has_right("CapEff:\t00000000a80425fb\n") && !has_right("CapEff:\t0\n") && !has_right(""));
    }

    #[test]
    fn a_process_goes_back() {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let find = || Reader::default().read().all.into_iter().find(|(it, _)| it.id == child.id()).unwrap().0;
        let found = find();
        let mut other = found.clone();
        other.began += 1;
        rank(&other, 15).unwrap();
        assert_eq!(find().nice, found.nice);
        rank(&found, 15).unwrap();
        assert_eq!(find().nice, 15);
        assert_eq!(rank(&found, 5).is_ok(), can_rank(15, 5, first_allowed()));
        child.kill().unwrap();
        child.wait().unwrap();
        rank(&found, 19).unwrap();
    }
}
