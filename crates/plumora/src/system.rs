//! What the settings read from the system, and what they change in it. The work is done by the
//! programs that the system has for it; what they do not remember is kept in ~/.config/plumora.

use crate::folders::in_home as home;
use crate::shell::{keep, kept, run};
use crate::style::{PLACES, Style, TILINGS};
use crate::words::LANGUAGES;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub mod asking;
pub mod cards;
pub mod frames;
mod hands;
pub mod pipes;
pub mod plugged;
mod pointers;
pub mod prints;
mod profiles;
pub mod programs;
mod screens;
pub mod seat;
pub mod sensors;
pub mod shortcuts;
mod sound;
pub mod startup;
pub mod thunder;
mod time;
mod trash;
pub mod window_menu;
pub mod wires;
pub mod zone;

pub use hands::{Hands, INPUT, known_layouts};
pub use pointers::Pointers;
pub use profiles::{choose_profile, chosen_profiles, name_of as name_of_profile, profiles};
#[cfg(test)]
pub use screens::Mode;
pub use screens::{Screen, keep_screens, restore_screens, screens, set_screens, wake_screens};
pub use sound::{hearing, playing, sound_devices};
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

/// The folder in which programs keep what a person has chosen.
fn config() -> PathBuf {
    crate::folders::config().unwrap_or_else(|| ".config".into())
}

/// The folders of the system for the same, the most important first.
fn config_dirs() -> Vec<PathBuf> {
    let folders = std::env::var_os("XDG_CONFIG_DIRS").filter(|folders| !folders.is_empty());
    let folders = folders.unwrap_or_else(|| "/etc/xdg".into());
    std::env::split_paths(&folders).filter(|folder| folder.is_absolute()).collect()
}

fn is_done(command: &mut Command) -> bool {
    command.status().is_ok_and(|status| status.success())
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

/// More than Debian has with all countries.
const MOST_LANGUAGES: usize = 600;

/// `locale` writes `th_TH.utf8` for `th_TH.UTF-8`.
fn read_languages(text: &str) -> Vec<usize> {
    let is_built = |name: &str| text.lines().any(|line| line.trim() == name.replace(".UTF-8", ".utf8"));
    (0..LANGUAGES.len()).filter(|index| is_built(LANGUAGES[*index].0)).collect()
}

/// The other languages that are set up on this computer: the locale, the name, and that in English.
pub fn other_languages() -> Vec<(String, String, String)> {
    let all = read_others(&ask(&["locale", "-a"]).unwrap_or_default());
    let named = all.into_iter().map(|locale| {
        let mut ask = Command::new("locale");
        let output = ask.args(["-k", "LC_ADDRESS", "LC_IDENTIFICATION"]).env("LC_ALL", &locale).output();
        let text = output.map(|output| String::from_utf8_lossy(&output.stdout).into_owned());
        let (name, english) = names_of(&text.unwrap_or_default(), &locale);
        (locale, name, english)
    });
    named.collect()
}

fn read_others(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim) {
        let Some((place, rest)) = line.split_once(".utf8") else { continue };
        let locale = format!("{place}.UTF-8{rest}");
        // `C` is no language. A name goes to a program, so that it has nothing odd in it.
        let is_name = place.len() >= 2
            && locale.chars().all(|sign| sign.is_ascii_alphanumeric() || "_-.@".contains(sign));
        if is_name && !all.contains(&locale) && LANGUAGES.iter().all(|(ours, _)| *ours != locale) {
            all.push(locale);
        }
    }
    all.truncate(MOST_LANGUAGES);
    all
}

/// How it calls itself, with its country, and how it is called in English.
fn names_of(text: &str, locale: &str) -> (String, String) {
    let value = |key: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='));
        line.map(|value| value.trim_matches('"').trim().to_string()).filter(|value| !value.is_empty())
    };
    let code = locale.split(['_', '.', '@']).next().unwrap_or_default();
    let english = value("language").unwrap_or_else(|| code.to_string());
    let name = value("lang_name").unwrap_or_else(|| english.clone());
    let place = value("country_name").or_else(|| value("territory"));
    (place.map_or(name.clone(), |place| format!("{name} ({place})")), english)
}

// ---- Programs

/// Who opens a kind of file, and who else could, by the names of their files, as `gio mime` tells it.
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

// ---- When nobody is there

/// After how many minutes the screen dims, goes dark and locks, and the computer sleeps. 0 is never.
pub type Idle = [u32; 4];

const IDLE: [&str; 4] = ["dim", "dark", "lock", "sleep"];
/// Nobody waits longer than a day.
const DAY: u32 = 24 * 60;

/// With the cable, and with the battery.
pub fn idle() -> [Idle; 2] {
    read_idle(&kept("idle").unwrap_or_default())
}

fn read_idle(text: &str) -> [Idle; 2] {
    let value = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
        line.and_then(|value| value.parse().ok()).map(|minutes: u32| minutes.min(DAY))
    };
    let fill = |own: [Option<u32>; 4], usual: Idle| std::array::from_fn(|at| own[at].unwrap_or(usual[at]));
    let cable = IDLE.map(value);
    // What was chosen before there were two is for both.
    let battery = std::array::from_fn(|at| value(&format!("battery-{}", IDLE[at])).or(cable[at]));
    [fill(cable, [0, 0, 10, 0]), fill(battery, [3, 5, 10, 20])]
}

fn idle_text([cable, battery]: [Idle; 2]) -> String {
    let lines = |before: &str, all: Idle| -> String {
        IDLE.iter().zip(all).map(|(name, minutes)| format!("{before}{name}={minutes}\n")).collect()
    };
    lines("", cable) + &lines("battery-", battery)
}

/// From `0,0,10,0`, in the order above.
pub fn read_minutes(text: &str) -> Option<Idle> {
    let all: Option<Vec<u32>> = text.split(',').map(|part| part.trim().parse().ok()).collect();
    all?.try_into().ok().filter(|all: &Idle| all.iter().all(|minutes| *minutes <= DAY))
}

pub fn set_idle(all: [Idle; 2], on_battery: bool) {
    keep("idle", &idle_text(all));
    follow_idle(on_battery);
}

/// Waits from now on as long as the person wants it with the cable, or with the battery.
pub fn follow_idle(on_battery: bool) {
    run(&["/usr/libexec/plumora-idle", if on_battery { "battery" } else { "cable" }]);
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
    fn every_language_of_the_computer_can_be_chosen() {
        let all = read_others(
            "C\nC.utf8\nPOSIX\nis_IS\nis_IS.iso88591\nis_IS.utf8\nth_TH.utf8\nks_IN.utf8@devanagari\n",
        );
        assert_eq!(all, ["is_IS.UTF-8", "ks_IN.UTF-8@devanagari"]);
        let text = "lang_name=\"íslenska\"\ncountry_name=\"Ísland\"\nlanguage=\"Icelandic\"\nterritory=\"Iceland\"\n";
        assert_eq!(names_of(text, "is_IS.UTF-8"), ("íslenska (Ísland)".to_string(), "Icelandic".to_string()));
        assert_eq!(names_of("lang_name=\"\"\n", "xx_YY.UTF-8"), ("xx".to_string(), "xx".to_string()));
    }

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
        assert_eq!(read_idle(""), [[0, 0, 10, 0], [3, 5, 10, 20]]);
        assert_eq!(read_idle("dark=5\nlock=0\nsleep=30\n"), [[0, 5, 0, 30], [3, 5, 0, 30]]);
        assert_eq!(read_idle("lock=soon\n")[0], [0, 0, 10, 0]);
    }

    #[test]
    fn the_battery_has_times_of_its_own() {
        let both = [[0, 15, 20, 0], [1, 2, 3, 4]];
        assert_eq!(read_idle(&idle_text(both)), both);
        assert_eq!(read_idle("dark=99999999\nbattery-dark=-1\n"), [[0, DAY, 10, 0], [3, DAY, 10, 20]]);
        assert_eq!(read_minutes("0,5, 10,0"), Some([0, 5, 10, 0]));
        for text in ["", "1,2,3", "1,2,3,4,5", "1,2,3,x", "1,2,3,1441", "-1,2,3,4"] {
            assert_eq!(read_minutes(text), None, "{text}");
        }
    }
}
