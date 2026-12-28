//! What somebody who helps has to know about the computer, as a text to send. It names no person, no
//! number of a device and no address.

use super::facts::processor;
use super::pages::gigabytes;
use super::*;
use std::io::Write;
use std::process::{Command, Stdio};

/// Settings that are more than a choice can hold anything: a note, a command, the path of a picture. Only of these
/// it is known that they name nobody.
const KNOWN: [&str; 14] = [
    "accent",
    "solid",
    "font",
    "font-title",
    "font-document",
    "font-code",
    "subpixels",
    "icon-theme",
    "program-theme",
    "pointer-theme",
    "shuffle",
    "title-buttons",
    "week-start",
    "since-christ",
];

impl Shell {
    pub(super) fn copy_report(&mut self) {
        let (style, language) = (self.style.clone(), self.language.locale().to_string());
        let work = move || copy(&report(&style, &language));
        self.worker.ask("report", work, |shell, done| shell.settings.reported = done);
    }
}

/// It goes through the input: everybody can read the words of a command.
fn copy(text: &str) -> bool {
    let child = Command::new("wl-copy").args(["--type", "text/plain"]).stdin(Stdio::piped()).spawn();
    let done = child.and_then(|mut child| {
        if let Some(mut to) = child.stdin.take() {
            to.write_all(text.as_bytes())?;
        }
        child.wait()
    });
    match done {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("the report cannot be copied: wl-copy: {error}");
            false
        }
    }
}

/// In English, which those who help can read.
fn report(style: &Style, language: &str) -> String {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default().trim().to_string();
    let first = |words: &[&str]| {
        let answer = system::ask(words).unwrap_or_default();
        answer.lines().next().unwrap_or_default().trim().to_string()
    };
    let system = system_name(&read("/etc/os-release"));
    let computer = ["sys_vendor", "product_name"].map(|name| read(&format!("/sys/class/dmi/id/{name}")));
    let cpu = processor(&read("/proc/cpuinfo")).or_else(|| processor(&system::ask(&["lscpu"])?));
    let share = |(used, all): (u64, u64)| format!("{} of {} in use", gigabytes(used), gigabytes(all));
    let screen = |screen: &system::Screen| {
        let mode = screen.mode.map_or("off".to_string(), |mode| mode.name());
        format!("{}: {mode}, {}%", screen.name, screen.scale)
    };
    let screens: Vec<String> = system::screens().iter().map(screen).collect();
    // Its second line, after the name of the program.
    let sound = system::ask(&["pipewire", "--version"]).unwrap_or_default();
    let sound = sound.lines().find_map(|line| line.split("libpipewire ").nth(1)).unwrap_or_default();
    let architecture = std::env::consts::ARCH;
    let lines = [
        ("Plumora", env!("CARGO_PKG_VERSION").to_string()),
        ("System", system),
        ("Kernel", format!("{} {architecture}", read("/proc/sys/kernel/osrelease"))),
        ("Compositor", first(&["labwc", "--version"])),
        ("Sound", if sound.is_empty() { String::new() } else { format!("PipeWire {sound}") }),
        ("Computer", computer.join(" ").trim().to_string()),
        ("Processor", cpu.unwrap_or_default()),
        ("Graphics", graphics().join("; ")),
        ("Memory", crate::resources::memory().map(share).unwrap_or_default()),
        ("Disk", facts::room().map(share).unwrap_or_default()),
        ("Screens", screens.join("; ")),
        ("Language", language.to_string()),
        ("Settings", changed(style)),
    ];
    write_report(&lines)
}

fn write_report(lines: &[(&str, String)]) -> String {
    let lines = lines.iter().filter(|(_, value)| !value.is_empty());
    lines.map(|(name, value)| format!("{name}: {}\n", value.replace(char::is_control, " "))).collect()
}

/// From the file that every system has.
fn system_name(text: &str) -> String {
    let name = text.lines().find_map(|line| line.strip_prefix("PRETTY_NAME="));
    name.unwrap_or_default().trim_matches(['"', '\'']).to_string()
}

/// What is not as it is without the person.
fn changed(style: &Style) -> String {
    let (own, usual) = (style.text(), Style::default().text());
    let is_harmless = |name: &str| {
        let setting = style::LOOK.iter().find(|setting| setting.about.name == name);
        KNOWN.contains(&name)
            || setting.is_some_and(|setting| !matches!(setting.kind, crate::setting::Kind::Own(..)))
    };
    let changed = own.lines().filter(|line| !usual.lines().any(|known| known == *line));
    // That there is one can matter, but not what it says.
    let told = changed.map(|line| match line.split_once('=') {
        Some((name, _)) if !is_harmless(name) => name,
        _ => line,
    });
    told.collect::<Vec<_>>().join(", ")
}

/// The cards with their drivers.
fn graphics() -> Vec<String> {
    let cards = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten();
    let is_card = |name: &str| {
        name.strip_prefix("card").is_some_and(|number| number.bytes().all(|c| c.is_ascii_digit()))
    };
    let mut cards: Vec<PathBuf> = cards
        .filter(|card| card.file_name().to_str().is_some_and(is_card))
        .map(|card| card.path().join("device"))
        .collect();
    cards.sort();
    let named = |card: PathBuf| {
        let about = ["udevadm", "info", "--query=property", "--path", &card.to_string_lossy()];
        let about = system::ask(&about).unwrap_or_default();
        let link = card.join("driver").read_link().ok();
        let driver =
            link.as_deref().and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
        card_name(&about, &driver)
    };
    cards.into_iter().filter_map(named).collect()
}

fn card_name(about: &str, driver: &str) -> Option<String> {
    let get = |key: &str| {
        let value = about.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='));
        value.unwrap_or_default().to_string()
    };
    let name = [get("ID_VENDOR_FROM_DATABASE"), get("ID_MODEL_FROM_DATABASE")].join(" ");
    let name = if name.trim().is_empty() { get("PCI_ID") } else { name };
    let driver = if driver.is_empty() { String::new() } else { format!("({driver})") };
    let all = format!("{} {driver}", name.trim());
    Some(all.trim().to_string()).filter(|all| !all.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_nobody() {
        let picture = Some(PathBuf::from("/home/mali/me.png"));
        let date = "'mali' dd".to_string();
        let style = Style { corners: 3, picture, date, ..Style::default() };
        let told = changed(&style);
        assert!(told.contains("corners=3") && told.contains("picture") && !told.contains("mali"), "{told}");
        // Whatever somebody writes into any of them.
        for setting in style::LOOK.iter().filter(|setting| !KNOWN.contains(&setting.about.name)) {
            let mut style = Style::default();
            if let crate::setting::Kind::Own(read, _) = setting.kind {
                read(&mut style, "/home/mali/a");
            }
            let told = changed(&style);
            assert!(!told.contains("mali"), "{told}");
        }
        assert_eq!(changed(&Style::default()), "");
        let text = report(&style, "th_TH.UTF-8");
        assert!(text.starts_with("Plumora: ") && text.contains("Language: th_TH.UTF-8\n"));
        assert!(!text.contains("mali"));
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        assert!(!text.lines().any(|line| line.ends_with(host.trim()) && !host.trim().is_empty()));
    }

    #[test]
    fn what_is_unknown_is_left_out() {
        let lines = [("One", "a\nb".to_string()), ("Two", String::new())];
        assert_eq!(write_report(&lines), "One: a b\n");
        assert_eq!(system_name("NAME=x\nPRETTY_NAME=\"Debian 13\"\n"), "Debian 13");
        assert_eq!(system_name(""), "");
        let about = "ID_VENDOR_FROM_DATABASE=Intel\nID_MODEL_FROM_DATABASE=UHD 620\nPCI_ID=8086:5917\n";
        assert_eq!(card_name(about, "i915").as_deref(), Some("Intel UHD 620 (i915)"));
        assert_eq!(card_name("PCI_ID=1234:1111\n", "").as_deref(), Some("1234:1111"));
        assert_eq!(card_name("", ""), None);
    }
}
