//! The programs that are installed, from their .desktop files.

use crate::words::{Language, Word};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    /// The name without a language, by which many people search too.
    pub english: String,
    pub command: Vec<String>,
    pub terminal: bool,
    /// The picture of the program, as PNG.
    pub icon: Option<PathBuf>,
    pub group: Group,
    /// The name of its windows, if its file says so.
    window: String,
    /// What people also call it, in small letters.
    words: String,
    /// Whether it wants the stronger one of two graphics cards.
    pub is_heavy: bool,
}

/// The groups of the start menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Office,
    Media,
    Tools,
    System,
}

impl Group {
    pub fn name(self) -> Word {
        match self {
            Self::Office => Word::Office,
            Self::Media => Word::Media,
            Self::Tools => Word::Tools,
            Self::System => Word::System,
        }
    }

    /// What a file says of a program that belongs here.
    pub fn category(self) -> &'static str {
        match self {
            Self::Office => "Office;",
            Self::Media => "AudioVideo;",
            Self::Tools => "Utility;",
            Self::System => "System;",
        }
    }

    pub fn of(categories: &str) -> Self {
        let has = |names: &[&str]| categories.split(';').any(|category| names.contains(&category));
        if has(&["PackageManager", "Settings", "TerminalEmulator", "Monitor", "Installer"]) {
            Self::System
        } else if has(&["AudioVideo", "Audio", "Video", "Graphics", "Player"]) {
            Self::Media
        } else if has(&["WebBrowser", "FileManager", "TextEditor", "Office", "Viewer"]) {
            Self::Office
        } else if has(&["System"]) {
            Self::System
        } else {
            Self::Tools
        }
    }
}

/// Our own files give programs of others a better name, or hide them.
const OURS: &str = "/usr/share/plumora/applications";

/// The later folder wins: Undora names and hides programs of Debian, a person has the last word.
pub fn folders() -> [String; 7] {
    let home = std::env::var("HOME").unwrap_or_default();
    [
        // Ubuntu has Firefox there.
        "/var/lib/snapd/desktop/applications".to_string(),
        "/var/lib/flatpak/exports/share/applications".to_string(),
        format!("{home}/.local/share/flatpak/exports/share/applications"),
        "/usr/share/applications".to_string(),
        OURS.to_string(),
        "/usr/local/share/applications".to_string(),
        format!("{home}/.local/share/applications"),
    ]
}

/// Whether a file is one of ours for a program that is not installed. It must not show that program.
fn is_idle(folder: &str, text: &str) -> bool {
    let command = values(text, "Desktop Entry").get("Exec").map(|command| split(command, None));
    folder == OURS && command.is_some_and(|command| command.first().is_some_and(|program| !is_there(program)))
}

/// How deep the folders in these can be. Wine makes four for the menus of Windows.
const DEPTH: usize = 8;

/// The files of the programs in a folder, each with the name of its program: a file `a.desktop` in the
/// folder `wine` belongs to `wine-a`.
fn files_in(folder: &Path, before: &str, depth: usize) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    for file in folder.read_dir().into_iter().flatten().flatten() {
        let (path, name) = (file.path(), file.file_name());
        let Some(name) = name.to_str() else { continue };
        if let Some(name) = name.strip_suffix(".desktop") {
            files.push((format!("{before}{name}"), path));
        } else if depth > 0 && !name.starts_with('.') && path.is_dir() {
            files.append(&mut files_in(&path, &format!("{before}{name}-"), depth - 1));
        }
    }
    files
}

/// All of them, for a folder as in `folders`.
pub fn files_below(folder: &Path) -> Vec<(String, PathBuf)> {
    files_in(folder, "", DEPTH)
}

/// The text of such a file. Something else with its name could be endless, or never answer.
pub fn text_in(path: &Path) -> Option<String> {
    const LARGEST: u64 = 1 << 20;
    let is_right = path.metadata().is_ok_and(|file| file.is_file() && file.len() <= LARGEST);
    is_right.then(|| std::fs::read_to_string(path).ok())?
}

/// The other way: the file of a program. Not every `-` in its name is a folder.
fn file_of(folder: &Path, id: &str, depth: usize) -> Option<PathBuf> {
    let file = folder.join(format!("{id}.desktop"));
    if file.is_file() {
        return Some(file);
    }
    let parts = id.match_indices('-').map(|(at, _)| (&id[..at], &id[at + 1..]));
    // A name such as `..` would lead out of the folder.
    let mut parts = parts.filter(|(name, _)| depth > 0 && !name.is_empty() && !name.starts_with('.'));
    parts.find_map(|(name, rest)| {
        let inner = folder.join(name);
        inner.is_dir().then(|| file_of(&inner, rest, depth - 1))?
    })
}

/// The files of a program with their texts, also of one that the start menu hides. The first is the one that
/// counts; it can say less than the one of the program itself, such as ours that has the name in every
/// language.
pub fn files_of(id: &str) -> Vec<(PathBuf, String)> {
    if id.contains('/') {
        return Vec::new();
    }
    let read = |folder: String| {
        let path = file_of(Path::new(&folder), id, DEPTH)?;
        let text = text_in(&path)?;
        (!is_idle(&folder, &text)).then_some((path, text))
    };
    folders().into_iter().rev().filter_map(read).collect()
}

/// The texts of the files of a program that is in the start menu.
fn texts_of(id: &str) -> Vec<String> {
    let texts: Vec<String> = files_of(id).into_iter().map(|(_, text)| text).collect();
    let is_shown = texts.first().is_some_and(|text| parse(id, text, &[]).is_some());
    if is_shown { texts } else { Vec::new() }
}

/// The texts of the files of a program that a menu can show, as `texts_of`, but without looking for its icon.
fn plain_texts_of(id: &str) -> Vec<String> {
    if id.contains('/') {
        return Vec::new();
    }
    let read = |folder: String| {
        let text = text_in(&file_of(Path::new(&folder), id, DEPTH)?)?;
        (!is_idle(&folder, &text)).then_some(text)
    };
    let texts: Vec<String> = folders().into_iter().rev().filter_map(read).collect();
    if texts.first().is_some_and(|text| is_for_people(text)) { texts } else { Vec::new() }
}

fn is_for_people(text: &str) -> bool {
    let values = values(text, "Desktop Entry");
    let is_hidden = ["NoDisplay", "Hidden"].iter().any(|key| values.get(key) == Some(&"true"));
    !is_hidden && values.get("Type") == Some(&"Application")
}

/// What the file of a program says under a key. Ours for the programs of others only have a few.
pub fn value_of(id: &str, key: &str) -> Option<String> {
    let find = |text: &String| values(text, "Desktop Entry").get(key).map(|value| value.to_string());
    plain_texts_of(id).iter().find_map(find)
}

/// Whether a program has no window of its own.
pub fn is_for_terminal(id: &str) -> bool {
    value_of(id, "Terminal").is_some_and(|value| value.trim() == "true")
}

/// The words that start a program.
pub fn command_of(id: &str) -> Option<Vec<String>> {
    Some(split(&value_of(id, "Exec")?, None)).filter(|words| !words.is_empty())
}

/// The names of the files of all programs, without anything else about them.
pub fn ids() -> Vec<String> {
    let files = folders().into_iter().flat_map(|folder| files_in(Path::new(&folder), "", DEPTH));
    let mut ids: Vec<String> = files.map(|(id, _)| id).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// One program, by the name of its file.
pub fn by_id(id: &str) -> Option<App> {
    plain_texts_of(id).iter().find_map(|text| parse(id, text, &[]))
}

/// What a program can do right from its icon: a short name, the name for people, and the command.
pub fn actions(id: &str, language: &Language) -> Vec<(String, String, Vec<String>)> {
    let of = |text: &String| actions_in(text, &language.keys());
    texts_of(id).iter().map(of).find(|actions| !actions.is_empty()).unwrap_or_default()
}

fn actions_in(text: &str, languages: &[&str]) -> Vec<(String, String, Vec<String>)> {
    let names = values(text, "Desktop Entry").get("Actions").copied().unwrap_or_default();
    let read = |action: &str| {
        let values = values(text, &format!("Desktop Action {action}"));
        let own = languages.iter().find_map(|language| values.get(format!("Name[{language}]").as_str()));
        let command = split(values.get("Exec")?, None);
        let name = own.or(values.get("Name"))?.to_string();
        (!command.is_empty()).then(|| (action.to_string(), name, command))
    };
    names.split(';').filter(|name| !name.is_empty()).filter_map(read).collect()
}

/// The command that opens a file with a program, if it opens files at all.
pub fn opening(id: &str, file: &str) -> Option<Vec<String>> {
    texts_of(id).iter().find_map(|text| opening_in(text, file))
}

/// The same for the text of its file.
pub fn opening_in(text: &str, file: &str) -> Option<Vec<String>> {
    let command = *values(text, "Desktop Entry").get("Exec")?;
    ["%f", "%F", "%u", "%U"].iter().any(|field| command.contains(field)).then(|| split(command, Some(file)))
}

/// One part of a .desktop file.
pub fn values<'a>(text: &'a str, part: &str) -> BTreeMap<&'a str, &'a str> {
    let mut values = BTreeMap::new();
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) == Some(part);
        } else if let Some((key, value)) = line.split_once('=').filter(|_| inside) {
            values.insert(key.trim(), value.trim());
        }
    }
    values
}

pub fn installed(language: &Language) -> Vec<App> {
    let mut found: BTreeMap<String, App> = BTreeMap::new();
    for folder in folders() {
        for (id, path) in files_in(Path::new(&folder), "", DEPTH) {
            let text = text_in(&path).unwrap_or_default();
            if is_idle(&folder, &text) {
                continue;
            }
            match parse(&id, &text, &language.keys()) {
                Some(app) => found.insert(id, app),
                None => found.remove(&id),
            };
        }
    }
    let mut apps: Vec<App> = found.into_values().collect();
    apps.sort_by_cached_key(|app| dictionary(&app.name));
    apps
}

fn parse(id: &str, text: &str, languages: &[&str]) -> Option<App> {
    let values = values(text, "Desktop Entry");
    let is_hidden = ["NoDisplay", "Hidden"].iter().any(|key| values.get(key) == Some(&"true"));
    // A program can be only for some desktops, or its file can be there without it.
    let is_named = |key: &str| values.get(key).map(|names| names.split(';').any(is_our_name));
    let is_elsewhere = is_named("OnlyShowIn") == Some(false) || is_named("NotShowIn") == Some(true);
    let is_gone = values.get("TryExec").is_some_and(|program| !program.is_empty() && !is_there(program));
    if is_hidden || is_elsewhere || is_gone { None } else { program(id, &values, languages) }
}

/// Whether a file means this desktop. The session has the same names.
fn is_our_name(name: &str) -> bool {
    ["Plumora", "labwc", "wlroots"].contains(&name)
}

/// The program of a text that stands for the one with this name.
pub fn from_text(id: &str, text: &str, languages: &[&str]) -> Option<App> {
    program(id, &values(text, "Desktop Entry"), languages)
}

/// The program of a file that stands somewhere else, such as on the desktop.
pub fn from_file(path: &Path, text: &str, languages: &[&str]) -> Option<App> {
    program(path.file_stem()?.to_str()?, &values(text, "Desktop Entry"), languages)
}

/// The name and the address of a file that leads into the web.
pub fn link(text: &str, languages: &[&str]) -> Option<(String, String)> {
    let values = values(text, "Desktop Entry");
    let address = values.get("URL").filter(|_| values.get("Type") == Some(&"Link"))?;
    let is_web = ["https://", "http://"].iter().any(|start| address.starts_with(start));
    is_web.then(|| Some((name_in(&values, languages)?, address.to_string())))?
}

pub fn name_in(values: &BTreeMap<&str, &str>, languages: &[&str]) -> Option<String> {
    let own = languages.iter().find_map(|language| values.get(format!("Name[{language}]").as_str()));
    own.or(values.get("Name")).map(|name| unescaped(name))
}

/// A text of such a file, in which a `\` begins a sign that cannot be written. `Exec` has rules of its own.
fn unescaped(value: &str) -> String {
    let (mut text, mut letters) = (String::with_capacity(value.len()), value.chars());
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            text.push(letter);
            continue;
        }
        match letters.next() {
            Some('s' | 'n' | 't' | 'r') => text.push(' '),
            Some('\\') | None => text.push('\\'),
            Some(other) => text.extend(['\\', other]),
        }
    }
    text
}

fn program(id: &str, values: &BTreeMap<&str, &str>, languages: &[&str]) -> Option<App> {
    if values.get("Type") != Some(&"Application") {
        return None;
    }
    let yes = |key: &str| values.get(key) == Some(&"true");
    let name = name_in(values, languages)?;
    let command = split(values.get("Exec")?, None);
    if command.is_empty() {
        return None;
    }
    let categories = values.get("Categories").copied().unwrap_or_default();
    let group = Group::of(categories);
    let own =
        |key: &str| languages.iter().find_map(|language| values.get(format!("{key}[{language}]").as_str()));
    let words = ["GenericName", "Keywords"].map(|key| [own(key), values.get(key)]);
    let words = words.into_iter().flatten().flatten().map(|words| words.to_lowercase().replace(';', " "));
    Some(App {
        id: id.to_string(),
        english: values.get("Name").map_or_else(|| name.clone(), |name| unescaped(name)),
        name,
        command,
        terminal: yes("Terminal"),
        icon: icon(values.get("Icon").copied().unwrap_or(id)),
        group,
        window: values.get("StartupWMClass").copied().unwrap_or_default().to_string(),
        words: words.collect::<Vec<_>>().join(" "),
        is_heavy: yes("PrefersNonDefaultGPU") || yes("X-KDE-RunOnDiscreteGpu"),
    })
}

/// The words of a command: quotes hold words together, and fields such as `%U` have the file that
/// is opened, or stay empty.
pub fn split(command: &str, file: Option<&str>) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    // In every value of such a file one backslash is written as two, before the rules for quotes.
    let command = command.replace("\\\\", "\\");
    let mut letters = command.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '"' => (quoted, any) = (!quoted, true),
            '\\' if quoted => word.extend(letters.next()),
            '%' => match (letters.next(), file) {
                (Some('%'), _) => word.push('%'),
                (Some('f' | 'F' | 'u' | 'U'), Some(file)) => word.push_str(file),
                _ => {}
            },
            ' ' if !quoted => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            _ => word.push(letter),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

/// The name as dictionaries sort it: Thai writes the vowels เ แ โ ใ ไ before the consonant
/// under which a word stands.
pub fn dictionary(name: &str) -> String {
    let mut letters: Vec<char> = name.to_lowercase().chars().collect();
    let mut place = 0;
    while place + 1 < letters.len() {
        if ('เ'..='ไ').contains(&letters[place]) {
            letters.swap(place, place + 1);
            place += 1;
        }
        place += 1;
    }
    letters.into_iter().collect()
}

/// Finds the picture of a program. The basic tools that Undora names by what they do have one
/// of the system; every other program keeps its own.
pub fn icon(name: &str) -> Option<PathBuf> {
    icon_or(name, "undora-program")
}

/// The same for a window whose program is unknown. Its frame shows this logo, too.
pub fn icon_of_window(name: &str) -> Option<PathBuf> {
    icon_or(name, "/usr/share/plumora/logo/undora.svg")
}

fn icon_or(name: &str, other: &str) -> Option<PathBuf> {
    find_icon(name).or_else(|| find_icon(other)).and_then(|file| as_png(&file))
}

/// The logo of a program that says only its name: the one of its file or of its windows, or the one
/// that people see. A logo can also have that name itself.
pub fn logo(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') {
        return None;
    }
    let of = |text: &str| values(text, "Desktop Entry").get("Icon").and_then(|icon| find_icon(icon));
    let folders = || folders().into_iter().rev();
    let by_file = || folders().find_map(|folder| of(&text_in(&file_of(Path::new(&folder), name, DEPTH)?)?));
    let mut all = folders().flat_map(|folder| files_in(Path::new(&folder), "", DEPTH));
    let mut by_name = || {
        all.find_map(|(id, path)| {
            text_in(&path).filter(|text| is_called(&id, text, name)).and_then(|text| of(&text))
        })
    };
    by_file().or_else(&mut by_name).or_else(|| find_icon(name)).or_else(|| find_icon(&name.to_lowercase()))
}

fn is_called(id: &str, text: &str, name: &str) -> bool {
    let is_it = |other: &str| other.to_lowercase() == name.to_lowercase();
    // Not the end of a long name: `org.a.Files` is not `org.b.Files`.
    let short = id.rsplit('.').next().filter(|_| !name.contains('.'));
    is_it(id)
        || short.is_some_and(is_it)
        || values(text, "Desktop Entry").iter().any(|(key, value)| {
            (*key == "Name" || key.starts_with("Name[") || *key == "StartupWMClass") && is_it(value)
        })
}

/// The picture with this name and no other.
pub fn icon_named(name: &str) -> Option<PathBuf> {
    find_icon(name).and_then(|file| as_png(&file))
}

/// Where most pictures of programs are.
pub fn icon_folders() -> [String; 5] {
    let home = std::env::var("HOME").unwrap_or_default();
    [
        "/usr/share/icons/Plumora/scalable/apps".to_string(),
        "/usr/share/icons/Papirus/64x64/apps".to_string(),
        "/usr/share/icons/hicolor/scalable/apps".to_string(),
        "/usr/share/pixmaps".to_string(),
        format!("{home}/.local/share/icons/hicolor/scalable/apps"),
    ]
}

fn find_icon(name: &str) -> Option<PathBuf> {
    // The name alone would find a folder, or something in another one.
    if name.is_empty() || name.contains("../") {
        return None;
    }
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|path| path.is_file());
    }
    if let Some(icon) = crate::themes::icon(name) {
        return Some(icon);
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let system = PathBuf::from("/usr/share/icons/Plumora/scalable/apps").join(format!("{name}.svg"));
    let own = [
        format!("{home}/.local/share/icons"),
        "/usr/share/icons".to_string(),
        "/var/lib/flatpak/exports/share/icons".to_string(),
        format!("{home}/.local/share/flatpak/exports/share/icons"),
    ];
    let sizes = ["scalable", "64x64", "128x128", "256x256", "96x96", "48x48", "512x512", "32x32"];
    let of_program = own.iter().flat_map(|folder| {
        sizes.iter().map(move |size| Path::new(folder).join("hicolor").join(size).join("apps"))
    });
    let others = ["/usr/share/pixmaps", "/usr/share/icons/Papirus/64x64/apps"].map(PathBuf::from);
    let files = of_program.chain(others).flat_map(|folder| {
        // Some names end in the kind of the file already.
        ["", ".svg", ".png"].map(|end| folder.join(format!("{name}{end}")))
    });
    let shown =
        |path: &PathBuf| path.extension().is_some_and(|end| end == "svg" || end == "png") && path.is_file();
    std::iter::once(system).chain(files).find(shown)
}

/// The picture of what is no program, such as a folder, a disk or a kind of file: the first of these
/// names that has one.
pub fn drawing(names: &[&str]) -> Option<PathBuf> {
    if let Some(chosen) = names.iter().find_map(|name| crate::themes::drawing(name)) {
        return as_png(&chosen);
    }
    const THEMES: [&str; 2] = ["/usr/share/icons/Plumora/scalable", "/usr/share/icons/Papirus/64x64"];
    let is_name = |name: &&&str| !name.is_empty() && !name.contains('/');
    // The better name counts more than the theme.
    let files = names.iter().filter(is_name).flat_map(|name| {
        THEMES.iter().flat_map(move |theme| {
            ["places", "mimetypes", "devices", "apps"]
                .map(|part| Path::new(theme).join(part).join(format!("{name}.svg")))
        })
    });
    files.into_iter().find(|file| file.is_file()).and_then(|file| as_png(&file))
}

/// Drawings become pictures once, and again after the program has brought a new one.
pub fn as_png(file: &Path) -> Option<PathBuf> {
    if file.extension().is_some_and(|end| end == "png") {
        return Some(file.to_path_buf());
    }
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    (file, file.metadata().ok()?.modified().ok()?).hash(&mut key);
    let folder = PathBuf::from(std::env::var_os("HOME")?).join(".cache/plumora/icons");
    let picture = folder.join(format!("{:016x}.png", key.finish()));
    // A computer that lost its power while it drew can leave an empty picture.
    if !picture.metadata().is_ok_and(|picture| picture.len() > 0) {
        // Two can want the same one at once, such as two signs beside each other on the bar.
        static TURN: AtomicU32 = AtomicU32::new(0);
        let turn = TURN.fetch_add(1, Ordering::Relaxed);
        let new = picture.with_extension(format!("{}-{turn}", std::process::id()));
        std::fs::create_dir_all(&folder).ok()?;
        let made = Command::new("rsvg-convert")
            .args(["--width", "96", "--height", "96", "--keep-aspect-ratio", "--output"])
            .args([&new, file])
            .status();
        if !made.is_ok_and(|status| status.success()) || std::fs::rename(&new, &picture).is_err() {
            eprintln!("{} cannot be drawn", file.display());
            _ = std::fs::remove_file(&new);
            return None;
        }
    }
    Some(picture)
}

impl App {
    /// A window whose program has no file.
    pub fn unknown(id: &str, title: &str, icon: Option<PathBuf>) -> Self {
        Self {
            id: id.to_string(),
            name: title.to_string(),
            english: String::new(),
            command: Vec::new(),
            terminal: false,
            icon,
            group: Group::Tools,
            window: String::new(),
            words: String::new(),
            is_heavy: false,
        }
    }

    /// Whether a window with this name belongs to it. Some programs give the short name
    /// `mousepad` to a window, although their file is `org.xfce.mousepad`, or the other way.
    pub fn owns(&self, window: &str) -> bool {
        if !window.is_empty() && window.eq_ignore_ascii_case(&self.window) {
            return true;
        }
        let short = |name: &str| name.rsplit('.').next().unwrap_or_default().to_lowercase();
        // Two long names must be the same: `org.a.Files` is not `org.b.Files`.
        let long = window.contains('.') && self.id.contains('.');
        if long { window.eq_ignore_ascii_case(&self.id) } else { short(window) == short(&self.id) }
    }

    /// Whether a window has the name of its command, as `code` of Visual Studio Code does. Several
    /// programs can start with the same command: this is only for windows that nobody owns.
    pub fn runs_as(&self, window: &str) -> bool {
        let file = self.command.first().and_then(|command| command.rsplit('/').next());
        file.is_some_and(|file| file.eq_ignore_ascii_case(window))
    }

    /// How well a search, in small letters, finds one of its names. 0 is not at all.
    pub fn fits(&self, wanted: &str) -> u32 {
        // What it is called comes before what it is called elsewhere, and that before what it does.
        let names = [(&self.name, 0), (&self.english, 5), (&self.id, 15), (&self.words, 25)];
        names
            .iter()
            .map(|(name, less)| crate::find::fits(name, wanted).saturating_sub(*less))
            .max()
            .unwrap_or(0)
    }

    pub fn start(&self) {
        self.start_with(&[]);
    }

    /// Starts it, with some variables more.
    pub fn start_with(&self, variables: &[(String, String)]) {
        let mut words = self.command.clone();
        if self.terminal {
            words = crate::system::programs::in_terminal(&words);
        }
        // `systemd-run` starts all the same, and only it would know that there is nothing to start.
        if !is_there(&words[0]) {
            return tell_missing(&words[0]);
        }
        // Without systemd, as in a container, there are no groups.
        if !has_groups(std::env::var_os("XDG_RUNTIME_DIR")) {
            return start_with(&words, variables);
        }
        // In a group of its own: a program that uses up the memory is ended without the desktop.
        // Its name tells `resources` whose it is.
        let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
        let name = format!("--unit={}{since}", crate::resources::group(&self.id));
        let group =
            ["systemd-run", "--user", "--scope", "--slice=app.slice", "--collect", "--quiet", &name, "--"];
        start_with(&group.map(str::to_string).into_iter().chain(words).collect::<Vec<_>>(), variables);
    }
}

/// Whether systemd runs for this person. `systemd-run` would start nothing without it.
fn has_groups(folder: Option<std::ffi::OsString>) -> bool {
    folder.is_some_and(|folder| Path::new(&folder).join("systemd/private").exists())
}

/// Starts a program and forgets it; the thread only waits so that no dead process stays.
pub fn start(words: &[String]) {
    start_with(words, &[]);
}

fn start_with(words: &[String], variables: &[(String, String)]) {
    let mut command = Command::new(&words[0]);
    command.args(&words[1..]).envs(variables.iter().map(|(name, value)| (name, value)));
    // Meant for the desktop only; other programs keep the usual ways of the C library.
    for name in ["MALLOC_ARENA_MAX", "MALLOC_TRIM_THRESHOLD_", "MALLOC_MMAP_THRESHOLD_"] {
        command.env_remove(name);
    }
    if let Some(home) = std::env::var_os("HOME") {
        command.current_dir(home);
    }
    // What it prints does not belong into the journal of the desktop.
    command.stdout(std::process::Stdio::null());
    match command.spawn() {
        Ok(mut child) => _ = std::thread::spawn(move || child.wait()),
        Err(error) => {
            eprintln!("cannot start {}: {error}", words[0]);
            tell_missing(&words[0]);
        }
    }
}

/// Starts a program and waits until it ends, away from the thread that draws. Whether it could do it.
pub fn call(words: &[&str]) -> bool {
    match Command::new(words[0]).args(&words[1..]).stdout(std::process::Stdio::null()).status() {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("cannot start {}: {error}", words[0]);
            tell_missing(words[0]);
            false
        }
    }
}

/// Whether there is a program with this name, or at this place.
pub fn is_there(program: &str) -> bool {
    let is_program = |path: &Path| {
        path.metadata().is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return is_program(Path::new(program));
    }
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| is_program(&folder.join(program)))
}

/// A button that does nothing tells nobody why. The message says which program is not there.
fn tell_missing(program: &str) {
    /// A slider would say it at every step.
    const AGAIN: Duration = Duration::from_secs(5);
    static LAST: Mutex<Option<(String, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|error| error.into_inner());
    if last.as_ref().is_some_and(|(name, since)| name == program && since.elapsed() < AGAIN) {
        return;
    }
    *last = Some((program.to_string(), Instant::now()));
    let name = program.rsplit('/').next().unwrap_or(program).to_string();
    // Not by `start`: if this one is missing too, nobody can be told.
    std::thread::spawn(move || {
        let text = Language::of_session().say(Word::Missing);
        let words = ["--app-name=undora", "--icon=dialog-warning", "--", &name, text];
        if let Err(error) = Command::new("notify-send").args(words).status() {
            eprintln!("cannot tell that {name} is missing: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_in_folders_have_the_folder_in_their_name() {
        let folder = std::env::temp_dir().join(format!("undora-apps-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("wine/My-Tools")).unwrap();
        for file in ["foot.desktop", "wine/a.desktop", "wine/My-Tools/b-c.desktop", "wine/readme.txt"] {
            std::fs::write(folder.join(file), "").unwrap();
        }
        let mut files = files_in(&folder, "", DEPTH);
        files.sort();
        let names: Vec<&str> = files.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(names, ["foot", "wine-My-Tools-b-c", "wine-a"]);
        for (id, path) in &files {
            assert_eq!(file_of(&folder, id, DEPTH).as_ref(), Some(path));
        }
        let inner = folder.join("wine");
        for id in ["..-foot", "-foot", "wine", "wine-", "a"] {
            assert_eq!(file_of(if id == "a" { &folder } else { &inner }, id, DEPTH), None, "{id}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_program_that_is_not_there_is_known_before_it_starts() {
        assert_eq!(["sh", "/bin/sh"].map(is_there), [true; 2]);
        assert_eq!(["undora-no-such-program", "/etc/passwd", "/etc", ""].map(is_there), [false; 4]);
    }

    #[test]
    fn a_message_finds_the_program_that_sent_it() {
        let text = "[Desktop Entry]\nName=Files\nName[th]=ไฟล์\nStartupWMClass=Thunar\n[Desktop Action a]\nName=New\n";
        let is_it = |name: &str| is_called("org.xfce.thunar", text, name);
        assert!(["org.xfce.Thunar", "thunar", "files", "ไฟล์"].iter().all(|name| is_it(name)));
        assert!(!["org.gnome.thunar", "New", "xfce", "File"].iter().any(|name| is_it(name)));
        assert!(logo("").is_none() && logo("../a").is_none());
    }

    #[test]
    fn groups_need_systemd() {
        let folder = std::env::temp_dir().join(format!("undora-groups-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("systemd")).unwrap();
        assert!(!has_groups(None));
        assert!(!has_groups(Some(folder.clone().into())));
        std::fs::write(folder.join("systemd/private"), "").unwrap();
        assert!(has_groups(Some(folder.clone().into())));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn our_name_for_a_program_that_is_not_installed_does_not_show_it() {
        let text =
            |program: &str| format!("[Desktop Entry]\nType=Application\nName=Store\nExec={program} %U\n");
        assert!(is_idle(OURS, &text("undora-no-such-program")));
        assert!(!is_idle(OURS, &text("sh")));
        // Others may name a program that only they can find.
        assert!(!is_idle("/usr/share/applications", &text("undora-no-such-program")));
    }

    #[test]
    fn some_programs_are_not_for_this_desktop() {
        let is_shown = |line: &str| {
            let text = format!("[Desktop Entry]\nType=Application\nName=a\nExec=a\n{line}\n");
            parse("a", &text, &[]).is_some()
        };
        for line in ["", "OnlyShowIn=XFCE;Plumora;", "NotShowIn=GNOME;", "TryExec=sh", "TryExec="] {
            assert!(is_shown(line), "{line}");
        }
        for line in ["OnlyShowIn=GNOME;", "NotShowIn=KDE;labwc;", "TryExec=undora-no-such-program"] {
            assert!(!is_shown(line), "{line}");
        }
    }

    #[test]
    fn what_is_no_file_is_not_read() {
        assert!(text_in(Path::new("/dev/zero")).is_none() && text_in(Path::new("/")).is_none());
        assert!(text_in(Path::new("/etc/passwd")).is_some());
        assert!(find_icon("").is_none() && find_icon("../../../etc/passwd").is_none());
    }

    #[test]
    fn thai_names_are_sorted_like_in_a_dictionary() {
        let mut names = ["ไฟล์", "Firefox", "ร้านแอป", "เครือข่าย", "จับภาพ", "เ"];
        names.sort_by_key(|name| dictionary(name));
        assert_eq!(names, ["Firefox", "เครือข่าย", "จับภาพ", "ไฟล์", "ร้านแอป", "เ"]);
    }

    #[test]
    fn commands_are_split_like_the_standard_says() {
        assert_eq!(split("foot --title \"a b\" %U", None), ["foot", "--title", "a b"]);
        assert_eq!(split(r#"sh -c "echo \"x\" 100%%""#, None), ["sh", "-c", "echo \"x\" 100%"]);
        assert!(split("  %f ", None).is_empty());
    }

    #[test]
    fn names_follow_the_language_and_hidden_programs_stay_hidden() {
        let text =
            "[Desktop Entry]\nType=Application\nName=Files\nName[th]=ไฟล์\nExec=files\n[Other]\nName=No\n";
        assert_eq!(parse("a", text, &["th_TH", "th"]).unwrap().name, "ไฟล์");
        assert_eq!(parse("a", text, &["de_DE", "de"]).unwrap().name, "Files");
        assert!(parse("a", &format!("{text}[Desktop Entry]\nNoDisplay=true\n"), &["th"]).is_none());
        let brazil = "[Desktop Entry]\nType=Application\nName=a\nName[pt]=b\nName[pt_BR]=c\nExec=x\n";
        assert_eq!(parse("a", brazil, &["pt_BR", "pt"]).unwrap().name, "c");
        assert!(parse("a", brazil, &["pt"]).unwrap().fits("a") > 0);
        let editor = parse("org.xfce.mousepad", brazil, &[]).unwrap();
        assert_eq!(
            ["Mousepad", "org.xfce.mousepad", "org.other.mousepad", ""].map(|name| editor.owns(name)),
            [true, true, false, false]
        );
        let code = text.replace("Exec=files", "Exec=/usr/share/code/code %F\nStartupWMClass=VS-Code");
        let code = parse("com.microsoft.VSCode", &code, &[]).unwrap();
        assert_eq!(["vs-code", "code", ""].map(|name| code.owns(name)), [true, false, false]);
        assert_eq!(["Code", "files", ""].map(|name| code.runs_as(name)), [true, false, false]);
        assert!(parse("Mousepad", text, &["th"]).unwrap().fits("mouse") > 0);
        let words = format!("{text}GenericName=File Manager\nKeywords=folder;disk;\n")
            .replace("[Other]\nName=No\n", "");
        let app = parse("a", &words, &[]).unwrap();
        assert!(app.fits("files") > app.fits("disk") && app.fits("disk") > 0 && app.fits("isk") == 0);
        let actions = format!(
            "{text}Actions=new;gone;\n[Desktop Action new]\nName=New\nName[th]=ใหม่\nExec=files --new %U\n"
        )
        .replace("[Other]\nName=No\n", "");
        let command = vec!["files".to_string(), "--new".to_string()];
        assert_eq!(actions_in(&actions, &["th"]), [("new".to_string(), "ใหม่".to_string(), command)]);
        assert_eq!(opening_in(text, "/a b"), None);
        let opening = opening_in(&text.replace("Exec=files", "Exec=files -- %U"), "/a b");
        assert_eq!(opening.unwrap(), ["files", "--", "/a b"]);
        for group in [Group::Office, Group::Media, Group::Tools, Group::System] {
            assert_eq!(Group::of(group.category()), group);
        }
        assert_eq!(Group::of("Graphics;Viewer;"), Group::Media);
        assert_eq!(Group::of("Office;Viewer;"), Group::Office);
        assert_eq!(Group::of("System;TerminalEmulator;"), Group::System);
        assert_eq!(Group::of(""), Group::Tools);
        assert!(parse("a", "[Desktop Entry]\nType=Application\nName=x\n", &["th"]).is_none());
    }

    #[test]
    fn a_sign_in_a_name_is_read_as_it_is_written() {
        let text = "[Desktop Entry]\nType=Application\nExec=a\nName=C:\\\\ and\\sD\nName[de]=x\\qy\\\n";
        let name = |languages: &[&str]| from_text("a", text, languages).unwrap().name;
        assert_eq!([name(&[]), name(&["de"])], ["C:\\ and D", "x\\qy\\"]);
    }
}
