//! How much room something needs.

use std::fs::{self, Metadata};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What it needs on the disk, without what is on others and without what links name.
pub fn size_of(path: &Path) -> u64 {
    let Ok(of) = fs::symlink_metadata(path) else { return 0 };
    let mut size = if of.is_dir() { 0 } else { on_disk(&of) };
    let mut waiting = if of.is_dir() { vec![path.to_path_buf()] } else { Vec::new() };
    while let Some(folder) = waiting.pop() {
        for one in fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(is) = one.metadata() else { continue };
            if is.dev() != of.dev() {
                continue;
            }
            size += on_disk(&is);
            if is.is_dir() {
                waiting.push(one.path());
            }
        }
    }
    size
}

/// A file with several names is counted once for all of them together.
fn on_disk(is: &Metadata) -> u64 {
    is.blocks() * 512 / if is.is_dir() { 1 } else { is.nlink().max(1) }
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

    use super::{shown, size_of};

    #[test]
    fn a_folder_is_as_large_as_what_is_in_it() {
        let folder = std::env::temp_dir().join(format!("plumora-room-{}", std::process::id()));
        fs::create_dir_all(folder.join("a/b")).unwrap();
        fs::write(folder.join("a/b/c"), vec![7; 300_000]).unwrap();
        std::os::unix::fs::symlink("/", folder.join("link")).unwrap();
        let size = size_of(&folder);
        assert!((300_000..600_000).contains(&size), "{size}");
        assert_eq!(size_of(&folder.join("none")), 0);
        assert!(size_of(&folder.join("a/b/c")) >= 300_000);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sizes_are_short() {
        let is = [(0, "0 MB"), (5_400_000, "5 MB"), (999_600_000, "1.0 GB"), (512_000_000_000, "512 GB")];
        assert!(is.into_iter().all(|(size, text)| shown(size) == text));
    }
}
