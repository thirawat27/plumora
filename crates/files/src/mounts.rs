//! The disks that are in use, and where they are.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// All that is on this computer. One in the network that does not answer would hold up the page.
const LOCAL: [&str; 3] = ["zfs", "btrfs", "bcachefs"];
/// Of programs and installers: they are always full.
const NO_DISKS: [&str; 3] = ["squashfs", "iso9660", "erofs"];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mount {
    pub place: PathBuf,
    /// The kind of file system.
    pub kind: String,
    /// The disk itself, such as `/dev/sda1`.
    pub from: PathBuf,
}

/// Never looks at a disk itself, as one that is broken would hold it up.
pub fn mounts() -> Vec<Mount> {
    read(&fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}

/// Folders of other computers that somebody has mounted.
const OF_OTHERS: [&str; 7] = ["nfs", "nfs4", "cifs", "smb3", "fuse.sshfs", "fuse.rclone", "fuse.davfs2"];

/// Those that are on other computers. They may not answer, so nothing here looks at them.
pub fn distant() -> Vec<Mount> {
    others(&fs::read_to_string("/proc/self/mountinfo").unwrap_or_default())
}

fn others(text: &str) -> Vec<Mount> {
    let one = |line: &str| {
        let (first, last) = line.split_once(" - ")?;
        let mut last = last.split(' ');
        let (kind, from) = (last.next()?, last.next()?);
        let place = plain(first.split(' ').nth(4)?);
        OF_OTHERS.contains(&kind).then(|| Mount { place: place.into(), kind: kind.into(), from: plain(from).into() })
    };
    text.lines().filter_map(one).collect()
}

/// The disks that are in use. One that is in several places counts at the shortest of them.
fn read(text: &str) -> Vec<Mount> {
    let mut found: HashMap<&str, Mount> = HashMap::new();
    for line in text.lines() {
        let Some((first, last)) = line.split_once(" - ") else { continue };
        let (first, last): (Vec<_>, Vec<_>) = (first.split(' ').collect(), last.split(' ').collect());
        let (Some(place), Some(kind), Some(from)) = (first.get(4), last.first(), last.get(1)) else { continue };
        if NO_DISKS.contains(kind) || !(from.starts_with("/dev/") || LOCAL.contains(kind)) {
            continue;
        }
        let place = PathBuf::from(plain(place));
        let length = |place: &Path| place.as_os_str().len();
        // Two parts of one file system have different numbers, but come from the same disk.
        let known = found.entry(from).or_insert_with(|| Mount {
            place: place.clone(),
            kind: (*kind).to_string(),
            from: plain(from).into(),
        });
        if length(&place) < length(&known.place) {
            known.place = place;
        }
    }
    let mut all: Vec<_> = found.into_values().collect();
    all.sort();
    all
}

/// The kernel writes a space as `\040`.
fn plain(place: &str) -> String {
    [("\\040", " "), ("\\011", "\t"), ("\\012", "\n"), ("\\134", "\\")]
        .iter()
        .fold(place.to_string(), |text, (written, is)| text.replace(written, is))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{others, read};

    #[test]
    fn each_disk_counts_once() {
        let text = "22 1 8:2 /root / rw - btrfs /dev/sda2 rw\n23 22 8:2 /home /home rw shared:1 - btrfs /dev/sda2 rw\n\
                    24 22 0:5 / /proc rw - proc proc rw\n25 22 8:3 / /media/My\\040Disk rw - ext4 /dev/sdb1 rw\n\
                    26 22 7:0 / /snap/a/1 ro - squashfs /dev/loop0 ro\n27 22 0:9 / /net rw - nfs4 host:/a rw\nnonsense\n";
        let is = [("/", "btrfs"), ("/media/My Disk", "ext4")];
        let all: Vec<_> = read(text).into_iter().map(|it| (it.place, it.kind)).collect();
        let distant = others(text).pop().unwrap();
        assert_eq!((distant.place, distant.from), ("/net".into(), "host:/a".into()));
        assert_eq!(all, is.map(|(place, kind)| (PathBuf::from(place), kind.to_string())));
    }
}
