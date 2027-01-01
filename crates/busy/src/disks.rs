//! Each disk with what it does now, and how full the file systems are.

use std::collections::HashMap;
use std::path::Path;

use rustix::fs::statvfs;

use crate::small::{number, rate, text};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    /// As the kernel calls it, such as `nvme0n1`.
    pub name: String,
    pub model: Option<String>,
    /// In bytes.
    pub size: Option<u64>,
    /// In a second. Nothing as long as it was looked at only once.
    pub moved: Option<(u64, u64)>,
    /// For which part of the time it had something to do, between 0 and 1.
    pub busy: Option<f32>,
}

/// What it has read and written since the computer began, and for how long it was busy, in thousandths of a second.
pub type Counted = HashMap<String, (u64, u64, Option<u64>)>;

/// From `/proc/diskstats`. `is_whole` says which of them are disks, and not parts of one or made of others.
pub fn counted(text: &str, is_whole: &dyn Fn(&str) -> bool) -> Counted {
    const SECTOR: u64 = 512;
    let of = |line: &str| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let of = |place: usize| parts.get(place)?.parse::<u64>().ok();
        let name = parts.get(2).filter(|name| is_whole(name))?;
        Some((name.to_string(), (of(5)? * SECTOR, of(9)? * SECTOR, of(12))))
    };
    text.lines().filter_map(of).collect()
}

pub fn disks(system: &Path, old: &Counted, now: &Counted, seconds: f64) -> Vec<Disk> {
    let of = |(name, now): (&String, &(u64, u64, Option<u64>))| {
        let folder = system.join("block").join(name);
        let old = old.get(name).filter(|_| seconds > 0.0);
        let busy = old.and_then(|old| {
            let worked = now.2?.saturating_sub(old.2?) as f64 / 1000.0;
            Some((worked / seconds).min(1.0) as f32)
        });
        Disk {
            name: name.clone(),
            model: text(&folder.join("device/model")).or_else(|| text(&folder.join("device/name"))),
            size: number(&folder.join("size")).filter(|size| *size > 0).map(|size| size * 512),
            moved: old.map(|old| (rate(old.0, now.0, seconds), rate(old.1, now.1, seconds))),
            busy,
        }
    };
    let mut all: Vec<Disk> = now.iter().map(of).collect();
    // A reader for cards without a card in it is no disk yet.
    all.retain(|disk| disk.size.is_some());
    all.sort_by(|one, other| one.name.cmp(&other.name));
    all
}

/// Some part of a disk with files on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filled {
    /// The folder in which its files are.
    pub place: String,
    /// Such as `ext4`.
    pub kind: String,
    pub used: u64,
    /// What everybody can use, without what is kept for administrators.
    pub all: u64,
}

/// Those of this computer. A server that does not answer would let everybody wait, and is left out.
pub fn filled(mounts: &str) -> Vec<Filled> {
    let of = |(place, kind): (String, String)| {
        let is = statvfs(place.as_str()).ok()?;
        let used = is.f_blocks.saturating_sub(is.f_bfree) * is.f_frsize;
        let all = used + is.f_bavail * is.f_frsize;
        (all > 0).then_some(Filled { place, kind, used, all })
    };
    places(mounts).into_iter().filter_map(of).collect()
}

/// The folders and kinds, from `/proc/self/mounts`. The same disk can be in several folders, and the shortest is enough.
fn places(mounts: &str) -> Vec<(String, String)> {
    // Programs of Snap and discs are always full.
    const FULL: [&str; 4] = ["squashfs", "iso9660", "udf", "erofs"];
    let mut all: Vec<(&str, String, &str)> = Vec::new();
    for line in mounts.lines() {
        let mut words = line.split(' ');
        let (Some(device), Some(place), Some(kind)) = (words.next(), words.next(), words.next()) else { continue };
        let is_disk = device.starts_with("/dev/") && !device.starts_with("/dev/loop");
        if !(is_disk || kind == "zfs") || FULL.contains(&kind) {
            continue;
        }
        let place = unescaped(place);
        match all.iter_mut().find(|(known, ..)| *known == device) {
            Some(known) if place.len() < known.1.len() => known.1 = place,
            Some(_) => {}
            None => all.push((device, place, kind)),
        }
    }
    all.sort_by(|one, other| one.1.cmp(&other.1));
    all.into_iter().map(|(_, place, kind)| (place, kind.to_string())).collect()
}

/// `/media/My\040disk`
fn unescaped(text: &str) -> String {
    let signs = [("\\040", " "), ("\\011", "\t"), ("\\012", "\n"), ("\\134", "\\")];
    signs.into_iter().fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{Counted, counted, disks, filled, places};
    use crate::small::copy;

    const BEFORE: &str = "\
 259       0 nvme0n1 100 0 2000 50 200 0 4000 80 0 1000 130 0 0 0 0 0 0\n \
 259       1 nvme0n1p1 100 0 2000 50 200 0 4000 80 0 1000 130\n   \
   8       0 sda 1 0 10 1 0 0 0 0 0 5 1\n   7       0 loop0 1 0 10 1 0 0 0 0 0 5 1\n broken\n   8 16 sdb 1 0\n";
    const AFTER: &str = " 259 0 nvme0n1 100 0 6000 50 200 0 4400 80 0 1500 130\n 8 0 sda 1 0 10 1 0 0 0 0 0 9000 1\n";

    fn whole(name: &str) -> bool {
        ["nvme0n1", "sda", "sdb"].contains(&name)
    }

    #[test]
    fn each_disk_is_counted_for_itself() {
        let (old, now) = (counted(BEFORE, &whole), counted(AFTER, &whole));
        assert_eq!((old.len(), old["nvme0n1"]), (2, (1_024_000, 2_048_000, Some(1000))));
        let folder = copy(
            "disks",
            &[
                ("block/nvme0n1/size", "2000\n"),
                ("block/nvme0n1/device/model", "Fast Disk 1T        \n"),
                ("block/sda/size", "4000\n"),
            ],
        );
        let all = disks(&folder, &old, &now, 2.0);
        assert_eq!(all.iter().map(|disk| disk.name.as_str()).collect::<Vec<_>>(), ["nvme0n1", "sda"]);
        assert_eq!((all[0].model.as_deref(), all[0].size), (Some("Fast Disk 1T"), Some(1_024_000)));
        assert_eq!((all[0].moved, all[0].busy), (Some((1_024_000, 102_400)), Some(0.25)));
        // It cannot be busier than always.
        assert_eq!((all[1].model.as_deref(), all[1].busy), (None, Some(1.0)));
        let first = disks(&folder, &Counted::new(), &now, 2.0);
        assert_eq!((first[0].moved, first[0].busy), (None, None));
        fs::write(folder.join("block/sda/size"), "0\n").unwrap();
        assert_eq!(disks(&folder, &old, &now, 2.0).len(), 1);
        fs::remove_dir_all(folder).unwrap();
        assert!(disks(Path::new("/nowhere"), &old, &now, 2.0).is_empty());
    }

    #[test]
    fn a_disk_is_shown_once() {
        let mounts = "sysfs /sys sysfs rw 0 0\n/dev/sda2 /home btrfs rw,subvol=/home 0 0\n\
            /dev/sda2 / btrfs rw,subvol=/ 0 0\n/dev/sda1 /boot/efi vfat rw 0 0\n/dev/loop3 /snap/a/1 squashfs ro 0 0\n\
            server:/a /net nfs4 rw 0 0\n/dev/sdb1 /media/My\\040disk exfat rw 0 0\ntank/home /tank zfs rw 0 0\nodd\n";
        let is = places(mounts);
        let is: Vec<_> = is.iter().map(|(place, kind)| (place.as_str(), kind.as_str())).collect();
        let wanted = [("/", "btrfs"), ("/boot/efi", "vfat"), ("/media/My disk", "exfat"), ("/tank", "zfs")];
        assert_eq!(is, wanted);
    }

    #[test]
    fn a_real_one_is_not_fuller_than_full() {
        let all = filled("/dev/a / ext4 rw 0 0\n/dev/b /no/such/folder ext4 rw 0 0\n");
        assert!(all.len() == 1 && all[0].used <= all[0].all && all[0].place == "/");
    }
}
