//! One process, as the kernel tells of it in `/proc`.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    pub parent: u32,
    pub user: u32,
    /// The kernel keeps 15 letters of it.
    pub name: String,
    /// When it began. Later another one can have the same number, but not both.
    pub began: u64,
    /// What it was called with. Those of the kernel itself have nothing.
    pub words: Vec<String>,
    /// The file that runs, if we may know it.
    pub file: String,
    /// For how long it has worked, in the ticks of the kernel.
    pub ticks: u64,
    /// The same of its children that have ended, and of theirs.
    pub waited: u64,
    /// In bytes, without what it shares with others.
    pub memory: u64,
    /// What it has read from the disks and written to them, if we may know it.
    pub disk: Option<(u64, u64)>,
    pub group: String,
    /// Set for programs in a box of Flatpak.
    pub boxed: Option<String>,
}

impl Process {
    /// Whether it still runs, and is no other one with its number.
    pub fn is_there(&self) -> bool {
        read(&Path::new("/proc").join(self.id.to_string()), self.id, 1).is_some_and(|now| now.began == self.began)
    }
}

/// Nothing if it has ended by now, also if nobody has heard of its end yet.
pub fn read(folder: &Path, id: u32, page: u64) -> Option<Process> {
    let text = |name: &str| fs::read(folder.join(name)).map(|text| String::from_utf8_lossy(&text).into_owned());
    let mut process = Process { id, user: fs::metadata(folder).ok()?.uid(), ..stat(&text("stat").ok()?)? };
    process.memory = memory(&text("statm").unwrap_or_default()) * page;
    process.words = text("cmdline").unwrap_or_default().split('\0').map(str::to_string).collect();
    process.words.truncate(process.words.iter().rposition(|word| !word.is_empty()).map_or(0, |last| last + 1));
    process.file =
        fs::read_link(folder.join("exe")).map(|file| file.to_string_lossy().into_owned()).unwrap_or_default();
    process.disk = text("io").ok().and_then(|text| disk(&text));
    process.group = text("cgroup").ok().and_then(|text| group(&text)).unwrap_or_default();
    // Only the box itself has this file at its root, and only somebody of the same user can look into it.
    process.boxed = text("root/.flatpak-info").ok().and_then(|text| boxed(&text));
    Some(process)
}

/// `7 (a name) S 1 …`, and a name can have all of these signs in it.
fn stat(text: &str) -> Option<Process> {
    let (name, rest) = (text.find('(')?, text.rfind(')')?);
    let of = |place: usize| text[rest + 1..].split_whitespace().nth(place)?.parse::<u64>().ok();
    let state = text[rest + 1..].split_whitespace().next()?;
    if matches!(state, "Z" | "X") {
        return None;
    }
    Some(Process {
        name: text.get(name + 1..rest)?.to_string(),
        parent: of(1)? as u32,
        ticks: of(11)? + of(12)?,
        waited: of(13)? + of(14)?,
        began: of(19)?,
        ..Process::default()
    })
}

fn memory(text: &str) -> u64 {
    let mut parts = text.split(' ').skip(1).map(|part| part.parse().unwrap_or(0));
    let (all, shared): (u64, u64) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    all.saturating_sub(shared)
}

fn disk(text: &str) -> Option<(u64, u64)> {
    let of = |name: &str| text.lines().find_map(|line| line.strip_prefix(name))?.trim().parse().ok();
    Some((of("read_bytes:")?, of("write_bytes:")?))
}

/// The last part of the group that a manager of the system has put it into.
fn group(text: &str) -> Option<String> {
    let line = text.lines().find(|line| line.starts_with("0::")).or_else(|| text.lines().next())?;
    Some(line.rsplit('/').next()?.to_string())
}

fn boxed(text: &str) -> Option<String> {
    text.lines().find_map(|line| line.strip_prefix("name=")).map(|name| name.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{boxed, disk, group, memory, stat};

    #[test]
    fn a_name_can_have_every_sign() {
        let text = "7 (a) S (b) 9) S 3 7 7 0 -1 4194304 1 2 3 4 50 6 0 0 20 0 1 0 8800 100 200 1\n";
        let process = stat(text).unwrap();
        assert_eq!((process.name.as_str(), process.parent), ("a) S (b) 9", 3));
        assert_eq!((process.ticks, process.began), (56, 8800));
        assert_eq!(stat("7 (a"), None);
        // It is dead, and only its parent does not know it yet.
        assert_eq!(stat(&text.replace(") S 3", ") Z 3")), None);
    }

    #[test]
    fn what_it_shares_does_not_count() {
        assert_eq!((memory("900 100 30 1 0 5 0\n"), memory("9 1 3"), memory("")), (70, 0, 0));
        assert_eq!(disk("rchar: 1\nread_bytes: 20\nwrite_bytes: 30\n"), Some((20, 30)));
        assert_eq!(disk(""), None);
    }

    #[test]
    fn its_group_and_its_box_have_names() {
        assert_eq!(group("0::/user.slice/a/app-org.a.B-7.scope\n").as_deref(), Some("app-org.a.B-7.scope"));
        assert_eq!(boxed("[Application]\nname=org.a.B\nruntime=x\n").as_deref(), Some("org.a.B"));
        assert_eq!(boxed("[Runtime]\nruntime=x\n"), None);
    }
}
