//! Computers with two graphics cards: one that saves energy and draws the desktop, and one for games.

use std::fs;
use std::path::Path;

const PLACE: &str = "/sys/class/drm";

/// The card that does not draw the desktop, and what tells a program to use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub told: Vec<(&'static str, String)>,
    /// Whether it is the faster one, as far as somebody can know.
    pub is_strong: bool,
}

/// Nothing where there is only one.
pub fn other_card() -> Option<Card> {
    other(Path::new(PLACE))
}

struct Found {
    /// As in `0000:01:00.0`.
    slot: String,
    driver: String,
    /// The system began with it.
    is_first: bool,
}

fn other(place: &Path) -> Option<Card> {
    let mut all: Vec<Found> = fs::read_dir(place).ok()?.flatten().filter_map(|entry| read(&entry.path())).collect();
    all.sort_by(|a, b| a.slot.cmp(&b.slot));
    let first = all.iter().position(|card| card.is_first)?;
    let first = all.remove(first);
    let card = all.into_iter().next()?;
    let told = if card.driver == "nvidia" {
        let words = [
            ("__NV_PRIME_RENDER_OFFLOAD", "1"),
            ("__GLX_VENDOR_LIBRARY_NAME", "nvidia"),
            ("__VK_LAYER_NV_optimus", "NVIDIA_only"),
        ];
        words.map(|(name, word)| (name, word.to_string())).to_vec()
    } else {
        vec![("DRI_PRIME", format!("pci-{}", card.slot.replace([':', '.'], "_")))]
    };
    // A desktop computer that draws with the one of NVIDIA has the slow one beside it.
    Some(Card { told, is_strong: !matches!(first.driver.as_str(), "nvidia" | "nouveau") })
}

/// Only cards on PCI: others, such as those of a screen on USB, draw nothing themselves.
fn read(card: &Path) -> Option<Found> {
    let name = card.file_name()?.to_str()?;
    if !name.strip_prefix("card")?.chars().all(|sign| sign.is_ascii_digit()) {
        return None;
    }
    let device = card.join("device");
    let about = fs::read_to_string(device.join("uevent")).ok()?;
    let value = |name: &str| about.lines().find_map(|line| line.strip_prefix(name)).map(str::to_string);
    let is_first = fs::read_to_string(device.join("boot_vga")).is_ok_and(|text| text.trim() == "1");
    Some(Found { slot: value("PCI_SLOT_NAME=")?, driver: value("DRIVER=")?, is_first })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, fs, process};

    use super::{Card, other};

    fn cards(name: &str, all: &[(&str, &str, &str, bool)]) -> PathBuf {
        let place = env::temp_dir().join(format!("plumora-cards-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&place);
        for (card, driver, slot, is_first) in all {
            let device = place.join(card).join("device");
            fs::create_dir_all(&device).unwrap();
            fs::write(device.join("uevent"), format!("DRIVER={driver}\nPCI_SLOT_NAME={slot}\n")).unwrap();
            fs::write(device.join("boot_vga"), if *is_first { "1\n" } else { "0\n" }).unwrap();
        }
        place
    }

    fn told(name: &str, all: &[(&str, &str, &str, bool)]) -> Option<Card> {
        let place = cards(name, all);
        let card = other(&place);
        fs::remove_dir_all(place).unwrap();
        card
    }

    #[test]
    fn the_one_that_does_not_draw_the_desktop_is_found() {
        let intel = ("card1", "i915", "0000:00:02.0", true);
        assert_eq!(told("one", &[intel, ("card1-eDP-1", "i915", "0000:00:02.0", true)]), None);
        let amd = told("amd", &[intel, ("card0", "amdgpu", "0000:03:00.0", false)]).unwrap();
        assert_eq!(amd, Card { told: vec![("DRI_PRIME", "pci-0000_03_00_0".into())], is_strong: true });
        let nvidia = told("nvidia", &[("card0", "nvidia", "0000:01:00.0", false), intel]).unwrap();
        assert!(nvidia.is_strong && nvidia.told.contains(&("__GLX_VENDOR_LIBRARY_NAME", "nvidia".into())));
        let slow = [("card0", "nvidia", "0000:01:00.0", true), ("card1", "i915", "0000:00:02.0", false)];
        assert!(!told("slow", &slow).unwrap().is_strong);
        // Nobody knows which one draws.
        assert_eq!(told("none", &[("card0", "i915", "0000:00:02.0", false)]), None);
    }
}
