//! How busy the whole computer is.

/// Counted since the computer began, and what there is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counted {
    /// For each core, how long it worked and how long there was. The first is for all of them.
    pub cores: Vec<(u64, u64)>,
    pub memory: (u64, u64),
    pub swap: (u64, u64),
    pub disk: (u64, u64),
    pub network: (u64, u64),
}

/// How busy it is now. Parts are between 0 and 1, and the rest is in bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Whole {
    pub processor: f32,
    pub cores: Vec<f32>,
    /// What is used, and what there is.
    pub memory: (u64, u64),
    pub swap: (u64, u64),
    /// Read and written in a second.
    pub disk: (u64, u64),
    /// Received and sent in a second.
    pub network: (u64, u64),
}

pub fn whole(before: &Counted, now: &Counted, seconds: f64) -> Whole {
    let part = |(old, new): (&(u64, u64), &(u64, u64))| {
        let (busy, all) = (new.0.saturating_sub(old.0), new.1.saturating_sub(old.1));
        if all == 0 { 0.0 } else { (busy as f32 / all as f32).min(1.0) }
    };
    let rate = |old: u64, new: u64| (new.saturating_sub(old) as f64 / seconds.max(0.001)) as u64;
    let rates = |old: (u64, u64), new: (u64, u64)| (rate(old.0, new.0), rate(old.1, new.1));
    let mut cores = before.cores.iter().zip(&now.cores).map(part);
    Whole {
        processor: cores.next().unwrap_or(0.0),
        cores: cores.collect(),
        memory: now.memory,
        swap: now.swap,
        disk: rates(before.disk, now.disk),
        network: rates(before.network, now.network),
    }
}

/// From `/proc/stat`.
pub fn cores(text: &str) -> Vec<(u64, u64)> {
    let of = |line: &str| {
        // What guests need is counted in the first ones already.
        let all: Vec<u64> = line.split_whitespace().skip(1).take(8).filter_map(|part| part.parse().ok()).collect();
        let whole: u64 = all.iter().sum();
        (whole - all.iter().skip(3).take(2).sum::<u64>(), whole)
    };
    text.lines().take_while(|line| line.starts_with("cpu")).map(of).collect()
}

/// From `/proc/meminfo`: the memory, and the swap. What the kernel gives back at once counts as free.
pub fn memory(text: &str) -> ((u64, u64), (u64, u64)) {
    let of = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
        line.and_then(|line| line.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) * 1024
    };
    let used = |all: &str, free: &str| (of(all).saturating_sub(of(free)), of(all));
    (used("MemTotal", "MemAvailable"), used("SwapTotal", "SwapFree"))
}

/// From `/proc/diskstats`. `is_whole` says which of them are disks, and not parts of one or made of others.
pub fn disk(text: &str, is_whole: &dyn Fn(&str) -> bool) -> (u64, u64) {
    const SECTOR: u64 = 512;
    let mut sum = (0, 0);
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let of = |place: usize| parts.get(place).and_then(|part| part.parse::<u64>().ok()).unwrap_or(0) * SECTOR;
        if parts.get(2).is_some_and(|name| is_whole(name)) {
            sum = (sum.0 + of(5), sum.1 + of(9));
        }
    }
    sum
}

/// From `/proc/net/dev`. `is_real` says which of them lead out of the computer.
pub fn network(text: &str, is_real: &dyn Fn(&str) -> bool) -> (u64, u64) {
    let mut sum = (0, 0);
    for (name, rest) in text.lines().filter_map(|line| line.split_once(':')) {
        let parts: Vec<u64> = rest.split_whitespace().map(|part| part.parse().unwrap_or(0)).collect();
        if let (Some(got), Some(sent), true) = (parts.first(), parts.get(8), is_real(name.trim())) {
            sum = (sum.0 + got, sum.1 + sent);
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::{Counted, cores, disk, memory, network, whole};

    #[test]
    fn the_kernel_tells_how_busy_it_is() {
        let text = "cpu  10 0 10 70 10 0 0 0 5 0\ncpu0 5 0 5 35 5 0 0 0 0 0\nintr 1\n";
        assert_eq!(cores(text), [(20, 100), (10, 50)]);
        let text = "MemTotal: 100 kB\nMemFree: 5 kB\nMemAvailable: 60 kB\nSwapTotal: 8 kB\nSwapFree: 8 kB\n";
        assert_eq!(memory(text), ((40 << 10, 100 << 10), (0, 8 << 10)));
        let text = " 8 0 sda 1 0 10 0 1 0 20 0 0\n 8 1 sda1 1 0 10 0 1 0 20 0 0\n";
        assert_eq!(disk(text, &|name| name == "sda"), (5120, 10240));
        let text = "Inter-| Receive\n lo: 5 0 0 0 0 0 0 0 5 0\n eth0: 7 0 0 0 0 0 0 0 9 0\n";
        assert_eq!(network(text, &|name| name != "lo"), (7, 9));
    }

    #[test]
    fn only_what_happened_since_counts() {
        let before = Counted { cores: vec![(20, 100)], network: (10, 0), ..Counted::default() };
        let now = Counted { cores: vec![(45, 200)], network: (30, 8), ..Counted::default() };
        let is = whole(&before, &now, 2.0);
        assert_eq!((is.processor, is.network), (0.25, (10, 4)));
        // Something was taken out, and nothing runs backwards.
        assert_eq!(whole(&now, &before, 2.0).network, (0, 0));
    }
}
