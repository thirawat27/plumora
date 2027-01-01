//! All that the kernel tells of one process. Some of it takes long to add up, so it is only read for the one that somebody
//! looks at.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::process::{Process, ticks};
use crate::small::text;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// As it is now.
    pub process: Process,
    /// The name of the one that has started it.
    pub parent: Option<String>,
    pub began: Option<SystemTime>,
    /// The folder in which it works.
    pub folder: Option<String>,
    /// How many files, pipes and connections it has open.
    pub files: Option<usize>,
    pub memory: Option<Split>,
    /// All of its group, and not only the last part.
    pub group: Option<String>,
}

/// In bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Split {
    /// Would be free without it.
    pub own: u64,
    /// Others use it as well.
    pub shared: u64,
    /// What has gone to the disk.
    pub swapped: u64,
}

/// Nothing if it has ended.
pub fn about(process: &Process) -> Option<About> {
    of(Path::new("/proc"), process, rustix::param::page_size() as u64)
}

fn of(processes: &Path, process: &Process, page: u64) -> Option<About> {
    let folder = processes.join(process.id.to_string());
    let now = crate::process::read(&folder, process.id, (page, true)).filter(|now| now.began == process.began)?;
    let parent = crate::process::read(&processes.join(now.parent.to_string()), now.parent, (page, false));
    let boot = text(&processes.join("stat")).and_then(|text| boot(&text));
    Some(About {
        parent: parent.map(|parent| parent.name),
        began: boot.and_then(|boot| boot.checked_add(ticks(now.began))),
        folder: fs::read_link(folder.join("cwd")).ok().map(|folder| folder.to_string_lossy().into_owned()),
        files: fs::read_dir(folder.join("fd")).ok().map(Iterator::count),
        memory: text(&folder.join("smaps_rollup")).and_then(|text| split(&text)),
        group: text(&folder.join("cgroup")).and_then(|text| group(&text)),
        process: now,
    })
}

/// When the computer began.
fn boot(text: &str) -> Option<SystemTime> {
    let seconds = text.lines().find_map(|line| line.strip_prefix("btime "))?.trim().parse().ok()?;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

fn split(text: &str) -> Option<Split> {
    let of = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok()?.checked_mul(1024)
    };
    let sum = |one, other| Some(of(one)? + of(other)?);
    Some(Split {
        own: sum("Private_Clean", "Private_Dirty")?,
        shared: sum("Shared_Clean", "Shared_Dirty")?,
        swapped: of("Swap").unwrap_or(0),
    })
}

fn group(text: &str) -> Option<String> {
    let line = text.lines().find(|line| line.starts_with("0::")).or_else(|| text.lines().next())?;
    line.splitn(3, ':').nth(2).filter(|group| !group.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{Duration, SystemTime};

    use super::{Split, about, boot, group, of, split};
    use crate::process::{Process, ticks};
    use crate::small::copy;

    #[test]
    fn the_memory_has_parts() {
        let text = "00400000-7ffd [rollup]\nRss: 90 kB\nPss: 50 kB\nShared_Clean: 30 kB\nShared_Dirty: 10 kB\n\
            Private_Clean: 20 kB\nPrivate_Dirty: 30 kB\nSwap: 5 kB\nSwapPss: 5 kB\n";
        assert_eq!(split(text), Some(Split { own: 50 << 10, shared: 40 << 10, swapped: 5 << 10 }));
        assert_eq!((split(""), split("Private_Clean: 1 kB\n")), (None, None));
    }

    #[test]
    fn groups_and_times_are_found() {
        assert_eq!(group("12:cpu:/a\n0::/user.slice/b.scope\n").as_deref(), Some("/user.slice/b.scope"));
        assert_eq!((group("4:cpu,cpuacct:/old\n").as_deref(), group("")), (Some("/old"), None));
        assert_eq!(boot("cpu 1\nbtime 90\n"), Some(SystemTime::UNIX_EPOCH + Duration::from_secs(90)));
        assert_eq!(boot("cpu 1\n"), None);
    }

    #[test]
    fn what_is_not_allowed_is_missing() {
        let stat = "7 (a) S 3 7 7 0 -1 4194304 1 2 3 4 50 6 0 0 20 0 1 0 8800 100 200 1\n";
        let folder = copy("about", &[("7/stat", stat), ("7/cgroup", "0::/\n"), ("stat", "odd\n")]);
        let process = Process { id: 7, began: 8800, ..Process::default() };
        let is = of(&folder, &process, 1).unwrap();
        assert_eq!((is.parent, is.began, is.folder, is.files, is.memory), (None, None, None, None, None));
        assert_eq!((is.group.as_deref(), is.process.parent), (Some("/"), 3));
        // Another one has its number now.
        assert_eq!(of(&folder, &Process { began: 1, ..process }, 1), None);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn this_program_knows_itself() {
        let own = crate::Reader::default().read().all.into_iter().find(|(it, _)| it.id == std::process::id()).unwrap();
        let is = about(&own.0).unwrap();
        assert!(is.files.unwrap() > 2 && is.folder.is_some() && is.began.unwrap() <= SystemTime::now());
        assert!(ticks(own.0.ticks) < Duration::from_secs(3600));
    }
}
