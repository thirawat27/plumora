//! What this computer is. Nothing of it says whose it is.

use std::fs::read_to_string;

use alovira::Ui;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::moving;
use crate::rows::{card, fact};

const DESKTOP: &str = to_say("Desktop");
const SYSTEM: &str = to_say("Operating system");
const KERNEL: &str = to_say("Kernel");
const PROCESSOR: &str = to_say("Processor");
const MEMORY: &str = to_say("Memory");
const GRAPHICS: &str = to_say("Graphics");

pub const FINDS: &[&str] =
    &[DESKTOP, SYSTEM, KERNEL, PROCESSOR, MEMORY, GRAPHICS, to_say("Version"), moving::FILE, moving::HEADING];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let facts = here.computer.about.get_or_insert_with(look).clone();
    card(ui, here, |ui, here| {
        for (name, value) in facts {
            let name = here.say(name);
            fact(ui, here, &name, &value);
        }
    });
    moving::draw(ui, here);
}

/// What the computer does not tell is left away.
fn look() -> Vec<(&'static str, String)> {
    let read = |path: &str| read_to_string(path).unwrap_or_default();
    let release = [read("/etc/os-release"), read("/usr/lib/os-release")].into_iter().find(|text| !text.is_empty());
    let mut facts = vec![
        (DESKTOP, format!("Plumora {}", env!("CARGO_PKG_VERSION"))),
        (SYSTEM, value(&release.unwrap_or_default(), "PRETTY_NAME", '=')),
        (KERNEL, read("/proc/sys/kernel/osrelease").trim().to_string()),
        (PROCESSOR, value(&read("/proc/cpuinfo"), "model name", ':')),
        (MEMORY, memory(&value(&read("/proc/meminfo"), "MemTotal", ':'))),
        (GRAPHICS, graphics()),
    ];
    facts.retain(|(_, value)| !value.is_empty());
    facts
}

/// Of the first line that begins with this name.
fn value(text: &str, name: &str, between: char) -> String {
    let of =
        |line: &str| line.split_once(between).filter(|(is, _)| is.trim() == name).map(|(_, value)| value.to_string());
    text.lines().find_map(of).unwrap_or_default().trim().trim_matches('"').to_string()
}

fn memory(kilobytes: &str) -> String {
    let number = kilobytes.trim_end_matches("kB").trim().parse::<f64>();
    number.map(|number| format!("{:.1} GB", number / f64::from(1 << 20))).unwrap_or_default()
}

/// The drivers of the cards, which is what somebody who helps wants to know.
fn graphics() -> String {
    let Ok(cards) = std::fs::read_dir("/sys/class/drm") else { return String::new() };
    let mut drivers: Vec<String> = cards
        .flatten()
        .filter(|card| card.file_name().to_string_lossy().trim_start_matches("card").parse::<u32>().is_ok())
        .map(|card| value(&read_to_string(card.path().join("device/uevent")).unwrap_or_default(), "DRIVER", '='))
        .filter(|driver| !driver.is_empty())
        .collect();
    drivers.sort();
    drivers.dedup();
    drivers.join(", ")
}

#[cfg(test)]
mod tests {
    use super::{memory, value};

    #[test]
    fn what_the_computer_tells_is_read() {
        assert_eq!(value("ID=void\nPRETTY_NAME=\"Void Linux\"\n", "PRETTY_NAME", '='), "Void Linux");
        assert_eq!(value("model name\t: A chip: fast\n", "model name", ':'), "A chip: fast");
        assert_eq!(value("", "ID", '='), "");
        assert_eq!(memory("16308212 kB"), "15.6 GB");
        assert_eq!(memory("much"), "");
    }
}
