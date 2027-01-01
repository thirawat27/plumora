//! The memory in its parts, and what the kernel has pressed together in it.

use std::path::Path;

use crate::small::{names, text};

/// In bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    pub all: u64,
    pub used: u64,
    /// What the kernel keeps of files as long as nobody else needs the room.
    pub cache: u64,
    pub free: u64,
    /// What has gone to the disk, and how much can.
    pub swap: Option<(u64, u64)>,
    /// How much is pressed together, and the room that it takes.
    pub pressed: Option<(u64, u64)>,
}

pub fn store(processes: &Path, system: &Path) -> Option<Store> {
    let store = parts(&text(&processes.join("meminfo"))?)?;
    Some(Store { pressed: pressed(&system.join("block")), ..store })
}

fn parts(text: &str) -> Option<Store> {
    let of = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok()?.checked_mul(1024)
    };
    let all = of("MemTotal").filter(|all| *all > 0)?;
    let free = of("MemFree")?.min(all);
    // The same as in the small picture above: what can be had at once is not used.
    let used = all - of("MemAvailable").unwrap_or(free).clamp(free, all);
    let swap = of("SwapTotal").filter(|all| *all > 0);
    let swap = swap.and_then(|all| Some((all.saturating_sub(of("SwapFree")?), all)));
    Some(Store { all, used, cache: all - used - free, free, swap, pressed: None })
}

/// Of all disks in the memory. Nothing if there is none, or if nothing is in it.
fn pressed(blocks: &Path) -> Option<(u64, u64)> {
    let of = |name: &String| {
        let text = text(&blocks.join(name).join("mm_stat"))?;
        let mut numbers = text.split_whitespace().map(|word| word.parse::<u64>().ok());
        let (whole, _, takes) = (numbers.next()??, numbers.next()??, numbers.next()??);
        Some((whole, takes))
    };
    let all = names(blocks).into_iter().filter(|name| name.starts_with("zram"));
    let sum = all.filter_map(|name| of(&name)).fold((0, 0), |sum, one| (sum.0 + one.0, sum.1 + one.1));
    (sum.0 > 0).then_some(sum)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{Store, parts, store};
    use crate::small::copy;

    const MEMORY: &str = "MemTotal:       100 kB\nMemFree:         20 kB\nMemAvailable:    60 kB\nBuffers:  5 kB\n\
        Cached:          40 kB\nSwapCached:       1 kB\nSwapTotal:       50 kB\nSwapFree:        30 kB\n";

    #[test]
    fn the_parts_are_the_whole() {
        let is = parts(MEMORY).unwrap();
        assert_eq!((is.used, is.cache, is.free), (40 << 10, 40 << 10, 20 << 10));
        assert_eq!((is.all, is.swap), (100 << 10, Some((20 << 10, 50 << 10))));
        // Old kernels do not say what can be had, and many computers have no swap.
        let old = parts("MemTotal: 100 kB\nMemFree: 20 kB\nSwapTotal: 0 kB\nSwapFree: 0 kB\n").unwrap();
        assert_eq!((old.used, old.cache, old.swap), (80 << 10, 0, None));
        // In some boxes more is free than there is.
        let odd = parts("MemTotal: 10 kB\nMemFree: 20 kB\nMemAvailable: 90 kB\n").unwrap();
        assert_eq!((odd.used, odd.cache, odd.free), (0, 0, 10 << 10));
        assert_eq!(
            (parts(""), parts("MemTotal: x kB\n"), parts("MemTotal: 0 kB\nMemFree: 0 kB\n")),
            (None, None, None)
        );
    }

    #[test]
    fn what_is_pressed_together() {
        let stat = "  4096000  1000000  1200000        0  1200000       12        0        0        0\n";
        let files = [("meminfo", MEMORY), ("block/zram0/mm_stat", stat), ("block/zram1/mm_stat", "odd")];
        let folder = copy("store", &files);
        assert_eq!(store(&folder, &folder).unwrap().pressed, Some((4_096_000, 1_200_000)));
        fs::write(folder.join("block/zram0/mm_stat"), "0 0 0 0 0 0 0 0 0\n").unwrap();
        assert_eq!(store(&folder, &folder).unwrap(), Store { pressed: None, ..parts(MEMORY).unwrap() });
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(store(Path::new("/nowhere"), Path::new("/nowhere")), None);
    }
}
