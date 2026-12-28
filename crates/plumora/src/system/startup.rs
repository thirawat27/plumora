//! What starts with a session: the files in the folders `autostart`, by the rules that all desktops share.
//! The one of the person comes before that of the system with the same name.

use super::{ask, config, config_dirs};
use crate::apps::{self, App};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Something that can start with the session.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The name of its file.
    pub file: String,
    pub app: App,
    pub is_on: bool,
    /// Whether only the person has it, so that it can go for good.
    pub is_own: bool,
    /// Whether the desktop does the same itself. Such a one is never on.
    pub is_done: bool,
    /// Whether its program is there.
    pub is_there: bool,
    /// How many seconds after the others it comes.
    pub delay: u32,
    /// What its file says, and what that of the system with this name says.
    text: String,
    system: Option<String>,
}

/// The longest wait. A file with nonsense must not mean never.
pub const LONGEST: u32 = 600;
/// More than this is no such file.
const LARGEST: u64 = 256 * 1024;
const PART: &str = "[Desktop Entry]";
const DELAY: &str = "X-GNOME-Autostart-Delay";
const ENABLED: &str = "X-GNOME-Autostart-enabled";

/// What the desktop does itself: two bars, two that show messages or two that lock the screen would be in each
/// other's way. Some of them are there for another desktop on the same computer.
const DONE: [&str; 65] = [
    // Bars and desktops.
    "xfce4-panel",
    "mate-panel",
    "lxqt-panel",
    "lxpanel",
    "budgie-panel",
    "waybar",
    "tint2",
    "polybar",
    "nwg-panel",
    "sfwbar",
    "plasmashell",
    "cinnamon",
    "xfdesktop",
    "nemo-desktop",
    "caja-desktop",
    "plank",
    // Messages.
    "mako",
    "dunst",
    "swaync",
    "xfce4-notifyd",
    "notification-daemon",
    "mate-notification-daemon",
    "lxqt-notificationd",
    "notify-osd",
    // The question for the password.
    "polkit-gnome-authentication-agent-1",
    "polkit-mate-authentication-agent-1",
    "polkit-kde-authentication-agent-1",
    "lxqt-policykit-agent",
    "lxpolkit",
    "xfce-polkit",
    // Windows and their shadows.
    "picom",
    "compton",
    "xfwm4",
    "marco",
    "openbox",
    "xcompmgr",
    // The lock, the energy and the light.
    "xfce4-power-manager",
    "mate-power-manager",
    "lxqt-powermanagement",
    "light-locker",
    "xss-lock",
    "xscreensaver",
    "mate-screensaver",
    "cinnamon-screensaver",
    "xfce4-screensaver",
    "swayidle",
    "gammastep",
    "gammastep-indicator",
    "redshift",
    "redshift-gtk",
    // Settings of other desktops.
    "xfsettingsd",
    "mate-settings-daemon",
    "lxsession",
    "touchegg-client",
    // What our own session starts when it is wanted.
    "kdeconnectd",
    "kdeconnect-indicator",
    "fcitx5",
    "im-launch",
    "nm-applet",
    "xdg-user-dirs-update",
    "orca",
    "pulseaudio",
    "start-pulseaudio-x11",
    "thunar-volman",
    "udiskie",
];

fn does_itself(program: &str) -> bool {
    DONE.contains(&program.rsplit('/').next().unwrap_or_default())
}

/// The values of the main part of a file, with the names in all languages.
fn values(text: &str) -> BTreeMap<&str, &str> {
    let mut lines = text.lines().map(str::trim).skip_while(|line| *line != PART).skip(1);
    let mut values = BTreeMap::new();
    for line in lines.by_ref().take_while(|line| !line.starts_with('[')) {
        if let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) {
            values.insert(key.trim(), value.trim());
        }
    }
    values
}

/// Sets values of the main part, or takes them away, and leaves everything else as it is.
fn with(text: &str, changes: &[(&str, Option<String>)]) -> String {
    let mut new = String::new();
    let mut inside = false;
    let add = |new: &mut String| {
        for (key, value) in changes {
            if let Some(value) = value {
                new.push_str(&format!("{key}={value}\n"));
            }
        }
    };
    for line in text.lines() {
        let is_part = line.trim_start().starts_with('[');
        let key = line.split('=').next().unwrap_or_default().trim();
        if inside && !is_part && changes.iter().any(|(known, _)| *known == key) {
            continue;
        }
        new.push_str(line);
        new.push('\n');
        if is_part {
            inside = !inside && line.trim() == PART;
            if inside {
                add(&mut new);
            }
        }
    }
    new
}

/// What decides about the files beside themselves.
struct World {
    /// The names of this desktop.
    desktops: Vec<String>,
    /// Whether services of systemd start what says so.
    has_systemd: bool,
    config: PathBuf,
    languages: [String; 2],
}

impl World {
    fn now(languages: [&str; 2]) -> Self {
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Plumora".to_string());
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
        Self {
            desktops: desktops.split(':').map(str::to_string).collect(),
            has_systemd: Path::new(&runtime).join("systemd/private").exists(),
            config: config(),
            languages: languages.map(str::to_string),
        }
    }

    /// Whether this file is for this desktop on this computer at all.
    fn wants(&self, values: &BTreeMap<&str, &str>) -> bool {
        let yes = |key: &str| values.get(key) == Some(&"true");
        let names_us = |key: &str| {
            let names = values.get(key)?.split(';');
            Some(
                names.filter(|name| !name.is_empty()).any(|name| self.desktops.iter().any(|own| own == name)),
            )
        };
        let program = values.get("TryExec").filter(|program| !program.is_empty());
        names_us("OnlyShowIn") != Some(false)
            && names_us("NotShowIn") != Some(true)
            && program.is_none_or(|program| apps::is_there(program))
            && !(self.has_systemd && (yes("X-systemd-skip") || yes("X-GNOME-HiddenUnderSystemd")))
            && values.get("AutostartCondition").is_none_or(|condition| self.is_so(condition))
    }

    /// Whether the condition of a file is true. One that nobody here knows is not.
    fn is_so(&self, condition: &str) -> bool {
        let words: Vec<&str> = condition.split_whitespace().collect();
        match words[..] {
            [] => true,
            ["if-exists", file] => self.config.join(file).exists(),
            ["unless-exists", file] => !self.config.join(file).exists(),
            ["GSettings", schema, key] => {
                ask(&["gsettings", "get", schema, key]).is_some_and(|answer| answer.trim() == "true")
            }
            _ => false,
        }
    }

    fn read(&self, file: &str, own: Option<String>, system: Option<String>) -> Option<Entry> {
        let text = own.clone().or_else(|| system.clone())?;
        let mut shown = values(&text);
        // One that is only turned off by the person can say nothing else.
        let is_bare = !shown.contains_key("Exec");
        if is_bare && own.is_some() {
            let is_off = shown.get("Hidden") == Some(&"true");
            shown = values(system.as_ref().filter(|_| is_off)?);
        }
        if !self.wants(&shown) {
            return None;
        }
        let source = if is_bare { system.as_ref()? } else { &text };
        let languages = [self.languages[0].as_str(), self.languages[1].as_str()];
        let app = apps::from_file(Path::new(file), source, &languages)?;
        let is_done = does_itself(&app.command[0]);
        let now = values(&text);
        let is_off = now.get("Hidden") == Some(&"true") || now.get(ENABLED) == Some(&"false");
        let delay = now.get(DELAY).and_then(|delay| delay.parse::<u32>().ok()).unwrap_or(0).min(LONGEST);
        let is_there = apps::is_there(&app.command[0]);
        // Something of the system without its program is nothing.
        if !is_there && own.is_none() {
            return None;
        }
        Some(Entry {
            file: file.to_string(),
            is_on: !is_off && !is_done,
            is_own: system.is_none(),
            app,
            is_done,
            is_there,
            delay,
            text: source.clone(),
            system,
        })
    }
}

fn folder() -> PathBuf {
    config().join("autostart")
}

fn read_file(path: &Path) -> Option<String> {
    // Not a pipe or a device that never ends.
    path.metadata().ok().filter(|file| file.is_file() && file.len() <= LARGEST)?;
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}

fn files(folder: &Path) -> Vec<(String, String)> {
    let files = folder.read_dir().into_iter().flatten().flatten();
    let name = |file: std::fs::DirEntry| file.file_name().into_string().ok();
    let names = files.filter_map(name).filter(|name| name.ends_with(".desktop") && !name.starts_with('.'));
    names
        .filter_map(|name| Some((read_file(&folder.join(&name))?, name)))
        .map(|(text, name)| (name, text))
        .collect()
}

/// All that can start with a session of this desktop, those of the person first. Asks other programs: not for
/// the thread that draws.
pub fn entries(languages: [&str; 2]) -> Vec<Entry> {
    let mut system: BTreeMap<String, String> = BTreeMap::new();
    for folder in config_dirs() {
        for (name, text) in files(&folder.join("autostart")) {
            system.entry(name).or_insert(text);
        }
    }
    all(&World::now(languages), files(&folder()).into_iter().collect(), system)
}

fn all(world: &World, mut own: BTreeMap<String, String>, mut system: BTreeMap<String, String>) -> Vec<Entry> {
    let names: std::collections::BTreeSet<String> = own.keys().chain(system.keys()).cloned().collect();
    let read = |name: &String| world.read(name, own.remove(name), system.remove(name));
    let mut entries: Vec<Entry> = names.iter().filter_map(read).collect();
    entries.sort_by_cached_key(|entry| (!entry.is_own, entry.is_done, apps::dictionary(&entry.app.name)));
    entries
}

impl Entry {
    /// What its file says when it is on or off, and starts so late. Nothing if that of the system says it.
    fn file_for(&self, on: bool, delay: u32) -> Option<String> {
        let as_system = self.system.as_ref().and_then(|text| World::delay_of(text)).unwrap_or(0) == delay;
        // What the person has written into a file of their own stays.
        let plain = |text: &str| with(text, &["Hidden", ENABLED, DELAY].map(|key| (key, None)));
        let as_system =
            as_system && self.system.as_ref().is_some_and(|text| plain(text) == plain(&self.text));
        if on && as_system && !self.is_own {
            let system = self.system.as_deref().unwrap_or_default();
            let is_on = values(system).get("Hidden") != Some(&"true")
                && values(system).get(ENABLED) != Some(&"false");
            if is_on {
                return None;
            }
        }
        let changes = [
            ("Hidden", (!on).then(|| "true".to_string())),
            (ENABLED, None),
            (DELAY, (delay > 0).then(|| delay.to_string())),
        ];
        Some(with(&self.text, &changes))
    }

    /// Turns it on or off, or lets it start later. What the system says stays as it is for all others.
    pub fn change(&mut self, on: bool, delay: u32) -> std::io::Result<()> {
        let delay = delay.min(LONGEST);
        let path = folder().join(&self.file);
        match self.file_for(on, delay) {
            Some(text) => write(&path, &text)?,
            None if path.exists() => std::fs::remove_file(&path)?,
            None => {}
        }
        (self.is_on, self.delay) = (on, delay);
        Ok(())
    }

    /// Takes away one that only the person has.
    pub fn forget(&self) -> std::io::Result<()> {
        if !self.is_own {
            return Err(std::io::Error::other("it belongs to the system"));
        }
        std::fs::remove_file(folder().join(&self.file))
    }

    pub fn command(&self) -> String {
        values(&self.text).get("Exec").copied().unwrap_or_default().to_string()
    }
}

impl World {
    /// A file of the person that starts here too, whatever other desktops it is for.
    fn let_in(&self, text: &str) -> String {
        let now = values(text);
        let names = |key: &str| now.get(key).map(|names| names.split(';').filter(|name| !name.is_empty()));
        let line = |names: Vec<&str>| names.iter().map(|name| format!("{name};")).collect::<String>();
        let is_us = |name: &&str| self.desktops.iter().any(|own| own == name);
        let only = names("OnlyShowIn").map(|names| {
            let mut names: Vec<_> = names.collect();
            if !names.iter().any(is_us) {
                names.extend(self.desktops.first().map(String::as_str));
            }
            line(names)
        });
        let not = names("NotShowIn").map(|names| line(names.filter(|name| !is_us(name)).collect()));
        let not = not.filter(|names| !names.is_empty());
        with(text, &[("OnlyShowIn", only), ("NotShowIn", not), ("Hidden", None), (ENABLED, None)])
    }

    fn delay_of(text: &str) -> Option<u32> {
        values(text).get(DELAY)?.parse().ok()
    }
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(folder())?;
    undora_shared::files::write_whole(path, text.as_bytes())
}

/// A program of the start menu starts with every session from now on.
pub fn add_program(id: &str) -> std::io::Result<()> {
    let value = |key: &str| apps::value_of(id, key);
    let command = value("Exec").ok_or_else(|| std::io::Error::other("it starts nothing"))?;
    let mut text = format!("{PART}\nType=Application\nName={}\n", value("Name").as_deref().unwrap_or(id));
    for (key, value) in ["Icon", "Terminal", "TryExec"].map(|key| (key, value(key))) {
        if let Some(value) = value {
            text += &format!("{key}={value}\n");
        }
    }
    text += &format!("Exec={command}\n");
    let path = folder().join(format!("{id}.desktop"));
    // The person can have one for another desktop, with words of its own: it starts here too from now on.
    match read_file(&path).filter(|own| values(own).contains_key("Exec")) {
        Some(own) => write(&path, &World::now(["", ""]).let_in(&own)),
        None => write(&path, &text),
    }
}

/// Whether a program of the start menu starts with every session. Nothing if the desktop does the same itself.
/// Asks other programs: not for the thread that draws.
pub fn program(id: &str, languages: [&str; 2]) -> Option<bool> {
    let file = format!("{id}.desktop");
    let is_done = apps::command_of(id).is_some_and(|words| does_itself(&words[0]));
    let entries = entries(languages);
    let entry = entries.iter().find(|entry| entry.file == file);
    (!is_done && entry.is_none_or(|entry| !entry.is_done)).then(|| entry.is_some_and(|entry| entry.is_on))
}

/// Lets a program of the start menu start with every session, or not any more.
pub fn set_program(id: &str, on: bool, languages: [&str; 2]) -> std::io::Result<()> {
    let file = format!("{id}.desktop");
    match entries(languages).into_iter().find(|entry| entry.file == file) {
        Some(entry) if !on && entry.is_own => entry.forget(),
        Some(mut entry) => entry.change(on, entry.delay),
        None if on => add_program(id),
        None => Ok(()),
    }
}

/// The same for a command that a person has typed.
pub fn add_command(command: &str) -> std::io::Result<()> {
    let words = super::shortcuts::words(command).filter(|words| !words.is_empty());
    let words = words.ok_or_else(|| std::io::Error::other("this is no command"))?;
    let program = words[0].rsplit('/').next().unwrap_or_default();
    let clean = |c: char| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' };
    let name: String = program.chars().map(clean).take(60).collect();
    let name = name.trim_start_matches(['.', '-']);
    let mut path = folder().join(format!("own-{name}.desktop"));
    let mut number = 2;
    while path.exists() {
        path = folder().join(format!("own-{name}-{number}.desktop"));
        number += 1;
    }
    write(&path, &of_command(&words, command))
}

fn of_command(words: &[String], command: &str) -> String {
    let quoted: Vec<String> = words.iter().map(|word| quote(word)).collect();
    // A backslash in a value begins a sign of its own.
    let name = command.replace('\\', "\\\\");
    format!(
        "{PART}\nType=Application\nName={name}\nIcon=utilities-terminal\nExec={}\n",
        quoted.join(" ").replace('\\', "\\\\")
    )
}

/// A word as these files want it. A percent sign is written twice.
fn quote(word: &str) -> String {
    let word = word.replace('%', "%%");
    let is_plain = |c: char| c.is_alphanumeric() || "-_./:=,+@%".contains(c);
    if !word.is_empty() && word.chars().all(is_plain) {
        return word;
    }
    let mut text = String::from('"');
    for letter in word.chars() {
        if matches!(letter, '"' | '`' | '$' | '\\') {
            text.push('\\');
        }
        text.push(letter);
    }
    text.push('"');
    text
}

// ---- When a session begins

/// Which files a session has started, so that a desktop that starts again only does the rest: the number of
/// the session, when it began, and their names.
#[derive(Debug, Default, PartialEq)]
struct Mark {
    session: String,
    since: f64,
    done: Vec<String>,
}

impl Mark {
    fn read(text: &str, session: &str, now: f64) -> Self {
        let mut lines = text.lines();
        let first = lines.next().and_then(|line| line.split_once(' '));
        let since = first.filter(|(known, _)| *known == session).and_then(|(_, since)| since.parse().ok());
        match since.filter(|since: &f64| (0.0..=now).contains(since)) {
            Some(since) => {
                Self { session: session.to_string(), since, done: lines.map(str::to_string).collect() }
            }
            None => Self { session: session.to_string(), since: now, done: Vec::new() },
        }
    }

    fn is_new(&self, now: f64) -> bool {
        self.since == now && self.done.is_empty()
    }
}

/// Seconds since the computer was turned on. The clock of the wall can jump when a session begins.
fn uptime() -> f64 {
    let text = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
    text.split(' ').next().and_then(|text| text.parse().ok()).unwrap_or_default()
}

/// Starts all that is on, once in a session, each after its time; and once those that were open before. Waits:
/// it needs a thread of its own. The rest is for others that also start once.
pub fn start_all(languages: [&str; 2], before: Vec<App>, rest: impl FnOnce()) {
    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    let path = Path::new(&runtime).join("undora-started");
    let session = std::env::var("LABWC_PID").unwrap_or_default();
    let now = uptime();
    let mark = Mark::read(&std::fs::read_to_string(&path).unwrap_or_default(), &session, now);
    let is_new = mark.is_new(now);
    if is_new && let Err(error) = std::fs::write(&path, format!("{session} {now}\n")) {
        // Without it all would start again with the desktop.
        return eprintln!("{}: {error}", path.display());
    }
    // Some systems let systemd start them for every desktop.
    let is_elsewhere = ["is-active", "--quiet", "xdg-desktop-autostart.target"];
    let is_elsewhere = std::process::Command::new("systemctl").arg("--user").args(is_elsewhere).status();
    let mut all =
        if is_elsewhere.is_ok_and(|status| status.success()) { Vec::new() } else { entries(languages) };
    all.retain(|entry| entry.is_on && entry.is_there && !mark.done.contains(&entry.file));
    all.sort_by_key(|entry| entry.delay);
    if is_new {
        let is_other = |app: &&App| !all.iter().any(|entry| entry.app.command == app.command);
        before.iter().filter(is_other).for_each(App::start);
        rest();
    }
    for entry in all {
        let wait = mark.since + f64::from(entry.delay) - uptime();
        if wait > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(wait));
            // Somebody can have turned it off, or the session has ended.
            let is_on = entries(languages).iter().any(|now| now.file == entry.file && now.is_on);
            if !is_on || !is_still_there(&session) {
                continue;
            }
        }
        // First the note: a desktop that ends just now starts nothing twice.
        let noted = std::fs::OpenOptions::new().append(true).open(&path);
        let noted = noted.and_then(|mut file| file.write_all(format!("{}\n", entry.file).as_bytes()));
        match noted {
            Ok(()) => entry.app.start(),
            Err(error) => eprintln!("{}: {error}", path.display()),
        }
    }
}

fn is_still_there(session: &str) -> bool {
    session.is_empty() || Path::new("/proc").join(session).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        World {
            desktops: ["Plumora", "labwc", "wlroots"].map(String::from).to_vec(),
            has_systemd: true,
            config: PathBuf::from("/no-such-folder"),
            languages: ["th_TH", "th"].map(String::from),
        }
    }

    fn file(more: &str) -> String {
        format!(
            "# mine\n{PART}\nType=Application\nName=A\nName[th]=ก\nExec=sh -c a %U\n{more}\n[Desktop Action b]\nHidden=true\nExec=b\n"
        )
    }

    fn read(own: Option<&str>, system: Option<&str>) -> Option<Entry> {
        world().read("a.desktop", own.map(file), system.map(file))
    }

    #[test]
    fn the_rules_of_the_files_are_kept() {
        let plain = read(None, Some("")).unwrap();
        assert!(plain.is_on && !plain.is_own && !plain.is_done && plain.is_there && plain.delay == 0);
        assert_eq!(
            (plain.app.name.as_str(), &plain.app.command),
            ("ก", &["sh", "-c", "a"].map(String::from).to_vec())
        );
        for shown in
            ["OnlyShowIn=GNOME;Plumora;", "NotShowIn=GNOME;", "TryExec=sh", "TryExec=", "NoDisplay=true"]
        {
            assert!(read(None, Some(shown)).is_some_and(|entry| entry.is_on), "{shown}");
        }
        for gone in [
            "OnlyShowIn=GNOME;",
            "OnlyShowIn=",
            "NotShowIn=KDE;labwc",
            "TryExec=/no/such",
            "X-systemd-skip=true",
            "X-GNOME-HiddenUnderSystemd=true",
            "AutostartCondition=if-exists a",
            "AutostartCondition=GNOME3 if-session x",
        ] {
            assert_eq!(read(None, Some(gone)), None, "{gone}");
        }
        assert!(read(None, Some("AutostartCondition=unless-exists a")).is_some());
        for off in ["Hidden=true", "X-GNOME-Autostart-enabled=false"] {
            assert!(read(None, Some(off)).is_some_and(|entry| !entry.is_on), "{off}");
            assert!(read(Some(off), Some("")).is_some_and(|entry| !entry.is_on), "{off}");
        }
        // The file of the person counts, also when it is on again.
        assert!(read(Some(""), Some("Hidden=true")).is_some_and(|entry| entry.is_on));
        for (text, delay) in [("5", 5), ("-5", 0), ("many", 0), ("99999", LONGEST)] {
            assert_eq!(read(None, Some(&format!("{DELAY}={text}"))).unwrap().delay, delay);
        }
        for broken in
            ["", "nonsense", "[Desktop Entry]\nHidden=true\n", "[Desktop Entry]\nType=Link\nURL=a\nName=a\n"]
        {
            assert_eq!(world().read("a.desktop", Some(broken.to_string()), None), None, "{broken}");
        }
        // Some programs only write that they are off.
        let bare = world().read("a.desktop", Some(format!("{PART}\nHidden=true\n")), Some(file(""))).unwrap();
        assert!(!bare.is_on && bare.app.name == "ก" && bare.file_for(true, 0).is_none());
    }

    #[test]
    fn one_for_another_desktop_keeps_what_it_says() {
        for (before, after) in [
            ("OnlyShowIn=GNOME;", "OnlyShowIn=GNOME;Plumora;"),
            ("NotShowIn=KDE;labwc", "NotShowIn=KDE;"),
            ("Hidden=true\nOnlyShowIn=wlroots;", "OnlyShowIn=wlroots;"),
        ] {
            let now = world().let_in(&file(before));
            assert_eq!(
                now,
                file("").replace("\n\n", "\n").replacen("Entry]\n", &format!("Entry]\n{after}\n"), 1),
                "{before}"
            );
            assert!(world().read("a.desktop", Some(now), None).is_some_and(|entry| entry.is_on), "{before}");
        }
    }

    #[test]
    fn what_the_desktop_does_itself_stays_off() {
        let panel = file("").replace("sh -c a", "/usr/bin/orca");
        let read = |own: Option<String>| world().read("a.desktop", own, Some(panel.clone()));
        // Nothing starts a program that is not there, and here is none.
        assert!(read(None).is_none());
        let entry = read(Some(panel.clone())).unwrap();
        // Two of them would be in each other's way, whoever has written the file.
        assert!(entry.is_done && !entry.is_on && !entry.is_there);
        assert!(DONE.iter().enumerate().all(|(place, name)| !DONE[place + 1..].contains(name)));
    }

    #[test]
    fn a_change_leaves_the_rest() {
        let entry = read(None, Some("")).unwrap();
        assert_eq!(entry.file_for(true, 0), None);
        let off = entry.file_for(false, 0).unwrap();
        assert_eq!(off, file("").replacen("[Desktop Entry]\n", "[Desktop Entry]\nHidden=true\n", 1));
        let mut again = world().read("a.desktop", Some(off), Some(file(""))).unwrap();
        assert!(!again.is_on);
        assert_eq!(again.file_for(true, 0), None);
        let late = again.file_for(true, 20).unwrap();
        assert!(late.contains(&format!("{DELAY}=20\n")) && !values(&late).contains_key("Hidden"));
        again = world().read("a.desktop", Some(late), None).unwrap();
        assert!(again.is_on && again.is_own && again.delay == 20);
        assert_eq!(again.file_for(true, 0), Some(file("")));
    }

    #[test]
    fn what_the_person_has_written_stays() {
        let own = file("").replace("Exec=sh -c a", "Exec=sh -c mine");
        let off = world().read("a.desktop", Some(own.clone()), Some(file(""))).unwrap();
        let off = off.file_for(false, 0).unwrap();
        let again = world().read("a.desktop", Some(off), Some(file(""))).unwrap();
        // On again it is as it was, and not that of the system.
        assert_eq!(again.file_for(true, 0), Some(own));
    }

    #[test]
    fn a_typed_command_stays_what_it_is() {
        for command in ["foot -e \"a b\"", "sh -c 'echo \"$HOME\" 100% \\\\ `x`'", "x \"\"", "ก ข"] {
            let words = super::super::shortcuts::words(command).unwrap();
            let text = of_command(&words, command);
            let entry = world().read("a.desktop", Some(text), None).unwrap();
            assert_eq!(entry.app.command, words, "{command}");
        }
    }

    #[test]
    fn a_session_starts_everything_once() {
        let new = Mark::read("", "7", 20.0);
        assert!(new.is_new(20.0));
        assert_eq!(
            Mark::read("7 20\na.desktop\n", "7", 30.0),
            Mark { session: "7".into(), since: 20.0, done: vec!["a.desktop".into()] }
        );
        assert!(!Mark::read("7 20\n", "7", 30.0).is_new(30.0));
        for other in ["8 20\na.desktop\n", "7\n", "7 never\n", "7 50\nb\n"] {
            assert!(Mark::read(other, "7", 30.0).is_new(30.0), "{other}");
        }
    }
}
