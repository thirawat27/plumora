//! The disks, and what needs the room on them.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::{fs, thread};

/// All that is on this computer. One in the network that does not answer would hold up the page.
const LOCAL: [&str; 3] = ["zfs", "btrfs", "bcachefs"];
/// Of programs and installers: they are always full.
const NO_DISKS: [&str; 3] = ["squashfs", "iso9660", "erofs"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub place: PathBuf,
    pub kind: String,
    pub size: u64,
    pub used: u64,
}

pub fn disks() -> Vec<Disk> {
    let text = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let full = |(place, kind): (PathBuf, String)| {
        let is = rustix::fs::statvfs(&place).ok()?;
        let (size, free) = (is.f_blocks.checked_mul(is.f_frsize)?, is.f_bfree.checked_mul(is.f_frsize)?);
        (size > 0).then(|| Disk { place, kind, size, used: size.saturating_sub(free) })
    };
    places(&text).into_iter().filter_map(full).collect()
}

/// Where each disk is, and of what kind. One that is in several places counts at the shortest of them.
fn places(text: &str) -> Vec<(PathBuf, String)> {
    let mut found: HashMap<&str, (PathBuf, String)> = HashMap::new();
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
        let known = found.entry(from).or_insert_with(|| (place.clone(), (*kind).to_string()));
        if length(&place) < length(&known.0) {
            known.0 = place;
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

/// What the folders in the home folder need, the largest first, as far as it is counted.
#[derive(Clone, Default)]
pub struct Folders(Arc<Mutex<Counted>>);

#[derive(Clone, Default)]
pub struct Counted {
    pub all: Vec<(PathBuf, u64)>,
    pub is_done: bool,
}

impl Folders {
    /// Begins to count. That can take minutes, so somebody else does it.
    pub fn count() -> Self {
        let folders = Self::default();
        let counted = folders.clone();
        let _ = thread::Builder::new().name("folders".into()).spawn(move || {
            let home = std::env::var_os("HOME").map(PathBuf::from).filter(|home| home.is_absolute());
            for folder in home.iter().flat_map(fs::read_dir).flatten().flatten() {
                // The page has been closed for long.
                if Arc::strong_count(&counted.0) == 1 {
                    return;
                }
                if folder.file_type().is_ok_and(|kind| kind.is_dir()) {
                    let size = size_of(&folder.path());
                    let mut counted = counted.lock();
                    counted.all.push((folder.path(), size));
                    counted.all.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
                }
            }
            counted.lock().is_done = true;
        });
        folders
    }

    pub fn now(&self) -> Counted {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Counted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What it needs on the disk, without what is on others and without what links name.
fn size_of(folder: &Path) -> u64 {
    let Ok(of) = fs::symlink_metadata(folder) else { return 0 };
    let mut size = 0;
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for one in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(is) = one.metadata() else { continue };
            if is.dev() != of.dev() {
                continue;
            }
            // A file with several names is counted once for each of them.
            size += is.blocks() * 512 / is.nlink().max(1).min(if is.is_dir() { 1 } else { u64::MAX });
            if is.is_dir() {
                waiting.push(one.path());
            }
        }
    }
    size
}

/// For people, as the makers of disks count.
pub fn shown(bytes: u64) -> String {
    const NAMES: [&str; 4] = ["MB", "GB", "TB", "PB"];
    let mut size = bytes as f64 / 1e6;
    let mut name = 0;
    while size >= 999.5 && name + 1 < NAMES.len() {
        size /= 1000.0;
        name += 1;
    }
    if size < 9.95 && name > 0 { format!("{size:.1} {}", NAMES[name]) } else { format!("{size:.0} {}", NAMES[name]) }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{places, shown, size_of};

    #[test]
    fn each_disk_counts_once() {
        let text = "22 1 8:2 /root / rw - btrfs /dev/sda2 rw\n23 22 8:2 /home /home rw shared:1 - btrfs /dev/sda2 rw\n\
                    24 22 0:5 / /proc rw - proc proc rw\n25 22 8:3 / /media/My\\040Disk rw - ext4 /dev/sdb1 rw\n\
                    26 22 7:0 / /snap/a/1 ro - squashfs /dev/loop0 ro\n27 22 0:9 / /net rw - nfs4 host:/a rw\nnonsense\n";
        let is = [("/", "btrfs"), ("/media/My Disk", "ext4")];
        assert_eq!(places(text), is.map(|(place, kind)| (PathBuf::from(place), kind.to_string())));
    }

    #[test]
    fn a_folder_is_as_large_as_what_is_in_it() {
        let folder = std::env::temp_dir().join(format!("plumora-room-{}", std::process::id()));
        fs::create_dir_all(folder.join("a/b")).unwrap();
        fs::write(folder.join("a/b/c"), vec![7; 300_000]).unwrap();
        std::os::unix::fs::symlink("/", folder.join("link")).unwrap();
        let size = size_of(&folder);
        assert!((300_000..600_000).contains(&size), "{size}");
        assert_eq!(size_of(&folder.join("none")), 0);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sizes_are_short() {
        let is = [(0, "0 MB"), (5_400_000, "5 MB"), (999_600_000, "1.0 GB"), (512_000_000_000, "512 GB")];
        assert!(is.into_iter().all(|(size, text)| shown(size) == text));
    }
}
