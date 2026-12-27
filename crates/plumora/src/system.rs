//! What the settings read from the system, and what they change in it. The work is done by the
//! programs that the system has for it; what they do not remember is kept in ~/.config/plumora.

use crate::shell::{keep, kept, run};
use crate::style::{PLACES, Style, TILINGS, pointer_theme};
use crate::words::LANGUAGES;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub mod asking;
pub mod cards;
mod hands;
mod pointers;
pub mod prints;
mod screens;
pub mod sensors;
mod sound;
pub mod thunder;
mod time;
mod trash;
pub mod wires;
pub mod zone;

pub use hands::{Hands, INPUT, known_layouts};
pub use pointers::Pointers;
#[cfg(test)]
pub use screens::Mode;
pub use screens::{Screen, keep_screens, restore_screens, screens, set_screens, wake_screens};
pub use sound::{Device, hearing, sound_devices};
pub use time::{is_clock_right, offset_of, zone, zones};
pub use trash::{delete_old_trash, is_old_trash_deleted};

/// What a program answers, in the words that it has for other programs.
pub fn ask(words: &[&str]) -> Option<String> {
    let output = Command::new(words[0]).args(&words[1..]).env("LC_ALL", "C").output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether the rest of Undora OS is there, and not only its desktop on another Debian. The package
/// `undora` brings this file.
pub fn is_whole() -> bool {
    static WHOLE: LazyLock<bool> = LazyLock::new(|| Path::new("/usr/share/undora/system").exists());
    *WHOLE
}

fn is_done(command: &mut Command) -> bool {
    command.status().is_ok_and(|status| status.success())
}

fn home(path: &str) -> Option<PathBuf> {
    Some(Path::new(&std::env::var_os("HOME")?).join(path))
}

/// The name of the system with its version, such as `Debian GNU/Linux 13 (trixie)`.
pub fn name() -> String {
    ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|file| read_name(&std::fs::read_to_string(file).ok()?))
        .unwrap_or_else(|| "Linux".to_string())
}

/// The file has the form of a shell: with quotes, without, or with a sign that is written as `\"`.
fn read_name(text: &str) -> Option<String> {
    let value = text.lines().find_map(|line| line.trim().strip_prefix("PRETTY_NAME="))?;
    let name = value.trim_matches(['"', '\'']).replace('\\', "");
    (!name.trim().is_empty()).then_some(name)
}

// ---- Languages

/// The places in `LANGUAGES` of those that the system has built. The list of the languages needs it
/// where there is only the desktop: Undora OS has them all.
pub fn languages() -> Vec<usize> {
    read_languages(&ask(&["locale", "-a"]).unwrap_or_default())
}

/// `locale` writes `th_TH.utf8` for `th_TH.UTF-8`.
fn read_languages(text: &str) -> Vec<usize> {
    let is_built = |name: &str| text.lines().any(|line| line.trim() == name.replace(".UTF-8", ".utf8"));
    (0..LANGUAGES.len()).filter(|index| is_built(LANGUAGES[*index].0)).collect()
}

// ---- Programs

/// What people open, and the kinds of files that belong to it. The first one tells who does it now.
pub const KINDS: [&[&str]; 7] = [
    &["x-scheme-handler/https", "x-scheme-handler/http", "text/html"],
    &["x-scheme-handler/mailto"],
    &["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp", "image/svg+xml"],
    &["video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/x-msvideo"],
    &["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-wav", "audio/mp4"],
    &["text/plain", "text/markdown"],
    &["application/pdf"],
];

/// Who opens a kind of file, and who else could, by the names of their files.
pub fn openers(kind: &str) -> (Option<String>, Vec<String>) {
    ask(&["gio", "mime", kind]).map(|text| read_openers(&text)).unwrap_or_default()
}

fn read_openers(text: &str) -> (Option<String>, Vec<String>) {
    let mut lines = text.lines();
    let first = lines.next().filter(|line| line.starts_with("Default"));
    let now = first.and_then(|line| line.rsplit_once(": ")).map(|(_, name)| name.trim().to_string());
    let mut all: Vec<String> = Vec::new();
    for name in lines.filter(|line| line.starts_with(char::is_whitespace)).map(str::trim) {
        if name.ends_with(".desktop") && !all.iter().any(|known| known == name) {
            all.push(name.to_string());
        }
    }
    (now, all)
}

pub fn set_opener(kinds: &[&str], name: &str) {
    for kind in kinds {
        _ = ask(&["gio", "mime", kind, name]);
    }
}

// ---- When nobody is there

/// After how many minutes the screen goes dark, locks, and the computer sleeps. 0 is never.
pub fn idle() -> [u32; 3] {
    read_idle(&kept("idle").unwrap_or_default())
}

fn read_idle(text: &str) -> [u32; 3] {
    let value = |name: &str, usual: u32| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        line.and_then(|value| value.parse().ok()).unwrap_or(usual)
    };
    [value("dark", 0), value("lock", 10), value("sleep", 0)]
}

pub fn set_idle([dark, lock, sleep]: [u32; 3]) {
    keep("idle", &format!("dark={dark}\nlock={lock}\nsleep={sleep}\n"));
    run(&["/usr/libexec/plumora-idle"]);
}

/// What the lid and the power button do, in the words of logind, which has these two to begin with.
pub fn buttons() -> [String; 2] {
    let text = std::fs::read_to_string("/etc/systemd/logind.conf.d/undora-buttons.conf").unwrap_or_default();
    [("HandleLidSwitch=", "suspend"), ("HandlePowerKey=", "poweroff")]
        .map(|(key, usual)| text.lines().find_map(|line| line.strip_prefix(key)).unwrap_or(usual).to_string())
}

/// Whether one of the devices says when a lid is closed: that is the first bit of its switches.
pub fn has_lid() -> bool {
    let devices = std::fs::read_dir("/sys/class/input").into_iter().flatten().flatten();
    devices
        .filter_map(|device| std::fs::read_to_string(device.path().join("device/capabilities/sw")).ok())
        .filter_map(|text| u64::from_str_radix(text.split_whitespace().last()?, 16).ok())
        .any(|switches| switches & 1 == 1)
}

// ---- The icons on the desktop

/// How large the pictures of the icons are: small, medium and large.
pub const ICONS: [u32; 3] = [40, 52, 72];
const DESK: [&str; 3] = ["xfconf-query", "-c", "xfce4-desktop"];

/// What the person has chosen for the icons of Xfce: a place in `style::ICONS`.
pub fn old_icons() -> usize {
    let value = |name: &str| {
        let answer = ask(&[&DESK[..], &["-p", name]].concat())?;
        answer.trim().parse::<u32>().ok()
    };
    if value("/desktop-icons/style") == Some(0) {
        return 0;
    }
    let size = value("/desktop-icons/icon-size").unwrap_or(ICONS[1]);
    1 + (0..ICONS.len()).min_by_key(|index| ICONS[*index].abs_diff(size)).unwrap_or(1)
}

pub fn set_old_icons(way: usize) {
    let set = |name: &str, kind: &str, value: &str| {
        run(&[&DESK[..], &["-p", name, "-n", "-t", kind, "-s", value]].concat());
    };
    if let Some(size) = way.checked_sub(1).and_then(|index| ICONS.get(index)) {
        set("/desktop-icons/icon-size", "uint", &size.to_string());
    }
    set("/desktop-icons/style", "int", if way == 0 { "0" } else { "2" });
    // It breaks long names into lines only when it starts, and does that again by itself.
    run(&["pkill", "-x", "xfdesktop"]);
}

// ---- Settings of GTK

pub fn setting(schema: &str, key: &str) -> String {
    let answer = ask(&["gsettings", "get", schema, key]).unwrap_or_default();
    answer.trim().trim_matches('\'').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_languages_of_the_system_are_known() {
        assert_eq!(read_languages("C\nC.utf8\nde_AT.utf8\nen_US.utf8\nPOSIX\nth_TH.utf8\n"), [0, 1]);
        assert!(read_languages("").is_empty());
        assert!(languages().iter().all(|index| *index < LANGUAGES.len()));
    }

    #[test]
    fn a_system_has_a_name() {
        let debian = "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nNAME=\"Debian GNU/Linux\"\n";
        assert_eq!(read_name(debian).as_deref(), Some("Debian GNU/Linux 13 (trixie)"));
        assert_eq!(read_name("ID=arch\nPRETTY_NAME='Arch Linux'").as_deref(), Some("Arch Linux"));
        assert_eq!(read_name("PRETTY_NAME=Alpine").as_deref(), Some("Alpine"));
        assert!(read_name("NAME=x\nPRETTY_NAME=\"\"").is_none() && read_name("").is_none());
        assert!(!name().is_empty());
    }

    #[test]
    fn openers_are_read() {
        let text = "Default application for “image/png”: a.desktop\nRegistered applications:\n\ta.desktop\n\t\
            b.desktop\nRecommended applications:\n\ta.desktop\n";
        assert_eq!(
            read_openers(text),
            (Some("a.desktop".into()), vec!["a.desktop".into(), "b.desktop".into()])
        );
        assert_eq!(
            read_openers("No default applications for “x”\nNo registered applications\n"),
            (None, vec![])
        );
    }

    #[test]
    fn a_lock_after_ten_minutes_is_usual() {
        assert_eq!(read_idle(""), [0, 10, 0]);
        assert_eq!(read_idle("dark=5\nlock=0\nsleep=30\n"), [5, 0, 30]);
        assert_eq!(read_idle("lock=soon\n"), [0, 10, 0]);
    }
}
