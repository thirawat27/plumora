//! How busy the computer is, and nothing more: cheap enough for something that is on the screen all day.

use std::fs;
use std::path::PathBuf;

use rustix::fs::statvfs;

use crate::whole::{cores, memory};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// Between 0 and 1. Nothing as long as it was looked at only once.
    pub processor: Option<f32>,
    /// What is used, and what there is, in bytes.
    pub memory: (u64, u64),
    /// The same for the disk with this folder.
    pub disk: (u64, u64),
}

/// Looks at two small files and one disk, and at no process.
#[derive(Debug)]
pub struct Pulse {
    place: PathBuf,
    folder: PathBuf,
    before: Option<(u64, u64)>,
}

impl Pulse {
    pub fn new(folder: PathBuf) -> Self {
        Self { place: "/proc".into(), folder, before: None }
    }

    pub fn read(&mut self) -> Beat {
        let text = |name: &str| fs::read_to_string(self.place.join(name)).unwrap_or_default();
        let now = cores(&text("stat")).first().copied();
        let processor = self.before.zip(now).and_then(|(old, new)| {
            let (busy, all) = (new.0.saturating_sub(old.0), new.1.saturating_sub(old.1));
            (all > 0).then(|| (busy as f32 / all as f32).min(1.0))
        });
        self.before = now;
        let disk = statvfs(&self.folder).map_or((0, 0), |is| {
            let used = is.f_blocks.saturating_sub(is.f_bfree) * is.f_frsize;
            // Without what is kept for administrators, as everywhere.
            (used, used + is.f_bavail * is.f_frsize)
        });
        Beat { processor, memory: memory(&text("meminfo")).0, disk }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::Pulse;
    use crate::small::copy;

    #[test]
    fn it_says_what_happened_since_the_last_look() {
        let files = [
            ("stat", "cpu  10 0 10 70 10 0 0 0\ncpu0 9 9 9 9 9 9 9 9\n"),
            ("meminfo", "MemTotal: 100 kB\nMemAvailable: 60 kB\n"),
        ];
        let folder = copy("pulse", &files);
        let mut pulse = Pulse { place: folder.clone(), ..Pulse::new(folder.clone()) };
        let first = pulse.read();
        assert_eq!((first.processor, first.memory), (None, (40 << 10, 100 << 10)));
        assert!(first.disk.0 <= first.disk.1 && first.disk.1 > 0, "{first:?}");
        // Without a new number there is nothing to say.
        assert_eq!(pulse.read().processor, None);
        fs::write(folder.join("stat"), "cpu  35 0 10 145 10 0 0 0\n").unwrap();
        assert_eq!(pulse.read().processor, Some(0.25));
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(pulse.read().memory, (0, 0));
    }
}
