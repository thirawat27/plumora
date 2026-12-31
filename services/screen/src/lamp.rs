//! The lamp behind the screen, as the kernel shows it: a folder with a file for each number.

use std::fs::{self, File};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use plumora_link::Light;
use rustix::event::{PollFd, PollFlags, poll};

/// Some lamps go out at 0, and then nobody sees how to turn them on again.
const DARKEST: u32 = 100;

pub struct Lamp {
    place: PathBuf,
    most: u32,
}

impl Lamp {
    /// Several can be there for one screen. The more the maker of the computer has said about one, the better it is.
    pub fn find(folder: &Path) -> Option<Self> {
        let lamps = folder.read_dir().ok()?.flatten().filter_map(|entry| {
            let place = entry.path();
            let most = number(&place.join("max_brightness")).filter(|most| *most > 0)?;
            let kind = fs::read_to_string(place.join("type")).unwrap_or_default();
            let order = match kind.trim() {
                "firmware" => 0,
                "platform" => 1,
                _ => 2,
            };
            Some((order, Self { place, most }))
        });
        lamps.min_by(|(a, one), (b, other)| (a, &one.place).cmp(&(b, &other.place))).map(|(_, lamp)| lamp)
    }

    pub fn place(&self) -> &Path {
        &self.place
    }

    pub fn name(&self) -> &str {
        self.place.file_name().and_then(|name| name.to_str()).unwrap_or_default()
    }

    pub fn light(&self) -> Option<Light> {
        Some(Light { now: number(&self.place.join("brightness"))?.min(self.most), most: self.most })
    }

    /// The nearest to this with which one still sees something.
    pub fn seen(&self, light: u32) -> u32 {
        light.clamp((self.most / DARKEST).max(1), self.most)
    }
}

fn number(place: &Path) -> Option<u32> {
    fs::read_to_string(place).ok()?.trim().parse().ok()
}

/// Calls `changed` whenever the kernel says that the light is another one, also if a key of the computer has done it by
/// itself. Until it is no use any more.
pub fn watch(place: &Path, mut changed: impl FnMut() -> bool) {
    let Ok(mut file) = File::open(place.join("actual_brightness")) else { return };
    let mut read = String::new();
    loop {
        read.clear();
        // The kernel only wakes whoever has read it since the last change.
        if file.rewind().and_then(|()| file.read_to_string(&mut read)).is_err() {
            return;
        }
        if !changed() {
            return;
        }
        let mut fds = [PollFd::new(&file, PollFlags::PRI)];
        while poll(&mut fds, None).is_err_and(|error| error == rustix::io::Errno::INTR) {}
        if !fds[0].revents().contains(PollFlags::PRI) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use plumora_link::Light;

    use super::Lamp;

    #[test]
    fn the_best_lamp_is_found_and_never_goes_out() {
        let folder = env::temp_dir().join(format!("plumora-lamps-{}", process::id()));
        assert!(Lamp::find(&folder).is_none());
        for (name, kind, now, most) in
            [("intel", "raw", "50", "96000"), ("acpi", "firmware", "9", "7"), ("none", "firmware", "0", "0")]
        {
            let place = folder.join(name);
            fs::create_dir_all(&place).unwrap();
            for (file, text) in [("type", kind), ("brightness", now), ("max_brightness", most)] {
                fs::write(place.join(file), format!("{text}\n")).unwrap();
            }
        }
        let lamp = Lamp::find(&folder).unwrap();
        assert_eq!((lamp.name(), lamp.light()), ("acpi", Some(Light { now: 7, most: 7 })));
        assert_eq!([lamp.seen(0), lamp.seen(3), lamp.seen(99)], [1, 3, 7]);
        fs::remove_dir_all(folder.join("acpi")).unwrap();
        assert_eq!(lamp.light(), None);
        let lamp = Lamp::find(&folder).unwrap();
        assert_eq!((lamp.name(), lamp.seen(0)), ("intel", 960));
        fs::remove_dir_all(&folder).unwrap();
    }
}
