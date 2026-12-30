//! What stands on the desktop: the files of its folder, and the places that are always there. What a file
//! is comes from GIO, as in the file manager, which also renames files and shows their properties.

use crate::apps::{self, App};
use crate::drives::{Device, Sort};
use crate::files;
use crate::folders;
use crate::system::ask;
use rustix::event::{PollFd, PollFlags};
use rustix::fs::{Access, inotify};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

mod cells;
mod silent;
mod small;

pub use cells::{Cell, Places, arrange_all, follow_name, key_of};
pub use silent::Again;
pub use small::make as make_small;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// What its place is kept under: the name of a file, or something with a `/` for all others.
    pub key: String,
    /// For people. Without one the desktop says what it is, in the language of the person.
    pub name: Option<String>,
    pub path: PathBuf,
    pub kind: Kind,
    /// As PNG, and since when it is there: a small picture of a file can become another one.
    pub picture: Option<PathBuf>,
    pub since: Option<SystemTime>,
    /// The address and the kind of a file of which the file manager could make a small picture.
    pub wish: Option<small::Wish>,
    /// Whether it leads to another place, and whether nobody here can read it.
    pub is_link: bool,
    pub is_closed: bool,
    /// A link to something that is no longer there.
    pub is_lost: bool,
    pub size: u64,
    /// When it was changed last, in seconds since 1970.
    pub time: i64,
    /// Such as `image/png`.
    pub mime: String,
    /// What is behind a drive.
    pub disk: Option<Device>,
}

impl Item {
    pub fn new(key: String, name: Option<String>, path: PathBuf, kind: Kind) -> Self {
        Self {
            key,
            name,
            path,
            kind,
            picture: None,
            since: None,
            wish: None,
            is_link: false,
            is_closed: false,
            is_lost: false,
            size: 0,
            time: 0,
            mime: String::new(),
            disk: None,
        }
    }

    fn drawn(mut self, picture: Option<PathBuf>) -> Self {
        self.since = picture.as_ref().and_then(|file| file.metadata().ok()?.modified().ok());
        self.picture = picture;
        self
    }

    /// Whether it is in the folder of the desktop, and not one of the places that are always there.
    pub fn is_file(&self) -> bool {
        !self.key.contains('/')
    }

    /// Whether files can be put into it.
    pub fn takes_files(&self) -> bool {
        match self.kind {
            Kind::Home | Kind::Trash | Kind::Folder => true,
            Kind::Drive => !self.path.as_os_str().is_empty(),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Home,
    Trash,
    Computer,
    Network,
    /// A disk that was plugged in. Without a path it is not open yet.
    Drive,
    Folder,
    File,
    Program(Box<App>),
    /// A file that would start something, and that nobody has allowed to do so yet.
    Stranger,
    /// An address in the web.
    Link(String),
    /// The folder with everything on the desktop: so many have found no room.
    More(usize),
}

/// What comes first among the files. Folders are always before them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Order {
    #[default]
    Name,
    Kind,
    /// The largest first.
    Size,
    /// The newest first.
    Date,
}

/// What the person wants to see beside the files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    pub home: bool,
    pub trash: bool,
    pub computer: bool,
    pub network: bool,
    pub order: Order,
    pub disks: Vec<Device>,
}

// ---- What is there

/// The folder of the desktop, unless that is the home folder itself, as for people who want none.
pub fn folder() -> Option<PathBuf> {
    folder_in(&folders::names(), &folders::home()?)
}

/// The documents of which the person wants copies, by their names.
pub fn templates() -> Vec<PathBuf> {
    let Some(home) = folders::home() else { return Vec::new() };
    let folder = named_folder(&folders::names(), "TEMPLATES", "Templates", &home);
    let entries = folder.and_then(|folder| folder.read_dir().ok()).into_iter().flatten().flatten();
    let is_shown = |path: &PathBuf| !path.file_name().unwrap_or_default().as_bytes().starts_with(b".");
    let mut files: Vec<PathBuf> =
        entries.map(|entry| entry.path()).filter(is_shown).filter(|path| path.is_file()).collect();
    files.sort_by_cached_key(|path| apps::dictionary(&shown_name(path)));
    files
}

/// From lines such as `XDG_DESKTOP_DIR="$HOME/Desktop"`.
fn folder_in(text: &str, home: &Path) -> Option<PathBuf> {
    named_folder(text, "DESKTOP", "Desktop", home)
}

fn named_folder(text: &str, name: &str, usual: &str, home: &Path) -> Option<PathBuf> {
    folders::named(text, name, home).unwrap_or_else(|| Some(home.join(usual)))
}

/// Everything that stands on the desktop, in the order in which it takes its places. `again` is called when
/// something answers that had not answered in time.
pub fn read(languages: &[&str], wanted: &Wanted, again: &silent::Again) -> Vec<Item> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let trash = if files::has_trash() { "user-trash-full" } else { "user-trash" };
    let places: [(bool, &str, PathBuf, Kind, &[&str]); 4] = [
        (wanted.computer, "/computer", "computer:///".into(), Kind::Computer, &["computer"]),
        (wanted.home, "/home", home, Kind::Home, &["user-home", "folder"]),
        (
            wanted.network,
            "/network",
            "network:///".into(),
            Kind::Network,
            &["network-workgroup", "folder-remote"],
        ),
        (wanted.trash, "/trash", "trash:///".into(), Kind::Trash, &[trash, "user-trash"]),
    ];
    let places = places.into_iter().filter(|(is_wanted, ..)| *is_wanted);
    let mut items: Vec<Item> = places
        .map(|(_, key, path, kind, names)| {
            Item::new(key.to_string(), None, path, kind).drawn(apps::drawing(names))
        })
        .collect();
    items.extend(wanted.disks.iter().map(|disk| {
        let names = match disk.sort {
            Sort::Disc => ["media-optical", "drive-optical"],
            Sort::Card => ["media-flash", "drive-removable-media"],
            Sort::Camera => ["camera-photo", "drive-removable-media"],
            Sort::Player => ["phone", "drive-removable-media"],
            Sort::Stick => ["drive-removable-media", "drive-harddisk"],
        };
        let key = format!("/drive/{}", key_of(OsStr::new(&disk.key)));
        // Without a name it is called what it is. A camera has only an address, and no folder.
        let name = (!disk.name.is_empty()).then(|| plain(&disk.name));
        let place = disk.place.clone().filter(|place| place.is_absolute()).unwrap_or_default();
        let mut item = Item::new(key, name, place, Kind::Drive);
        item.disk = Some(disk.clone());
        item.drawn(apps::drawing(&names))
    }));
    if let Some(folder) = folder() {
        items.extend(files(&folder, languages, wanted.order, again));
        items.push(Item::new("/more".into(), None, folder, Kind::More(0)).drawn(apps::drawing(&["folder"])));
    }
    items
}

pub fn shown_name(path: &Path) -> String {
    plain(&path.file_name().unwrap_or(path.as_os_str()).to_string_lossy())
}

/// The name of a file can have a line of its own in it, or a sign that turns the letters after it around, so
/// that a program looks like a picture.
fn plain(name: &str) -> String {
    let is_turn = |letter: char| matches!(letter, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    name.replace(|letter: char| letter.is_control(), " ").replace(is_turn, "\u{FFFD}")
}

/// The places of the disks that the file manager has mounted for this person.
pub fn drives(mounts: &[u8], person: &str) -> Vec<PathBuf> {
    let above = [format!("/run/media/{person}/"), format!("/media/{person}/")];
    let points =
        mounts.split(|byte| *byte == b'\n').filter_map(|line| line.split(|byte| *byte == b' ').nth(4));
    let mut found: Vec<PathBuf> = points
        .map(unescaped)
        .filter(|point| above.iter().any(|above| point.starts_with(above.as_bytes())))
        .map(|point| PathBuf::from(OsString::from_vec(point)))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The kernel writes a space in a name as `\040`.
fn unescaped(text: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(text.len());
    let mut rest = text;
    while let [first, after @ ..] = rest {
        let number = (*first == b'\\').then(|| after.get(..3)).flatten();
        let number = number.and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        plain.push(number.unwrap_or(*first));
        rest = if number.is_some() { &after[3..] } else { after };
    }
    plain
}

fn files(folder: &Path, languages: &[&str], order: Order, again: &silent::Again) -> Vec<Item> {
    let is_shown = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().as_bytes();
        !name.starts_with(b".") && !name.ends_with(b"~")
    };
    let entries = folder.read_dir().into_iter().flatten().flatten();
    let paths: Vec<PathBuf> = entries.map(|entry| entry.path()).filter(is_shown).collect();
    let (paths, silent) = silent::part(paths, again);
    let facts = known_facts(&paths);
    let items = paths.into_iter().map(|path| {
        let facts = facts.get(&path).cloned().unwrap_or_default();
        item(path, &facts, languages)
    });
    let mut items: Vec<Item> = items.chain(silent.into_iter().map(silent_item)).collect();
    sort(&mut items, order);
    items
}

fn sort(items: &mut [Item], order: Order) {
    items.sort_by_cached_key(|item| {
        let is_folder = item.kind == Kind::Folder;
        let mime = if order == Order::Kind && !is_folder { item.mime.clone() } else { String::new() };
        let number = match order {
            Order::Size if !is_folder => u64::MAX - item.size,
            Order::Date => u64::MAX - item.time.max(0) as u64,
            _ => 0,
        };
        (!is_folder, mime, number, in_order(item.name.as_deref().unwrap_or_default()))
    });
}

/// The name for an order in which 2 comes before 10.
fn in_order(name: &str) -> String {
    let mut all = String::new();
    let name = apps::dictionary(name);
    let mut rest = name.as_str();
    while let Some(start) = rest.find(|letter: char| letter.is_ascii_digit()) {
        let end =
            rest[start..].find(|letter: char| !letter.is_ascii_digit()).map_or(rest.len(), |end| start + end);
        let number = rest[start..end].trim_start_matches('0');
        // A longer number is a larger one. No name has more than 255 letters.
        all.push_str(&format!("{}{:03}{number}", &rest[..start], number.len()));
        rest = &rest[end..];
    }
    all + rest
}

/// Something that leads to a server that does not answer. Whoever asks more about it waits as well.
fn silent_item(path: PathBuf) -> Item {
    let mut item =
        Item::new(key_of(path.file_name().unwrap_or_default()), Some(shown_name(&path)), path, Kind::File);
    (item.is_link, item.is_lost) = (true, true);
    item.drawn(apps::drawing(&["text-x-generic"]))
}

fn item(path: PathBuf, facts: &Facts, languages: &[&str]) -> Item {
    let key = key_of(path.file_name().unwrap_or_default());
    let kind = if path.is_dir() { Kind::Folder } else { Kind::File };
    let mut item = Item::new(key, Some(shown_name(&path)), path, kind);
    let access = if item.kind == Kind::Folder { Access::READ_OK | Access::EXEC_OK } else { Access::READ_OK };
    item.is_closed = rustix::fs::access(&item.path, access).is_err();
    if let Ok(data) = item.path.symlink_metadata() {
        (item.is_link, item.size, item.time) = (data.is_symlink(), data.len(), data.mtime());
    }
    item.is_lost = item.is_link && !item.path.exists();
    item.is_closed &= !item.is_lost;
    item.mime = facts.kind.clone();
    if item.kind == Kind::File && item.path.extension().is_some_and(|end| end == "desktop") {
        item.kind = Kind::Stranger;
        let text = apps::text_in(&item.path).unwrap_or_default();
        if let Some((name, address)) = apps::link(&text, languages) {
            (item.kind, item.name) = (Kind::Link(address), Some(name));
        } else if is_trusted(&item.path, &facts.sum)
            && let Some(app) = apps::from_file(&item.path, &text, languages)
        {
            (item.name, item.picture) = (Some(app.name.clone()), app.icon.clone());
            item.kind = Kind::Program(Box::new(app));
        }
    }
    let usual = match item.kind {
        Kind::Folder => "folder",
        Kind::Stranger => "application-x-executable",
        Kind::Link(_) => "text-html",
        _ => "text-x-generic",
    };
    let can_be_small = item.kind == Kind::File && !item.is_closed && small::can_be_small(&facts.kind);
    let made = || small::find(&facts.address, small::time_of(&item.path)?);
    let thumbnail = || {
        let known = facts.thumbnail.clone().filter(|file| file.is_file());
        known.or_else(|| can_be_small.then(made).flatten())
    };
    let drawing = || {
        // The name of a program that is a stranger is in its file, and its picture would be too.
        let names = facts.icons.iter().map(String::as_str).filter(|_| item.kind != Kind::Stranger);
        apps::drawing(&names.chain([usual]).collect::<Vec<_>>())
    };
    let own = item.picture.take().or_else(thumbnail);
    if own.is_none() && can_be_small {
        item.wish = Some((facts.address.clone(), facts.kind.clone()));
    }
    let picture = own.or_else(drawing);
    item.drawn(picture)
}

/// Whether a file may start its program: one that the system or the person has among the programs, or one
/// that was allowed. The file manager marks those with the sum of what was in them, and so does `trust`.
fn is_trusted(path: &Path, sum: &str) -> bool {
    let Ok(real) = path.canonicalize() else { return false };
    if apps::folders().iter().any(|folder| real.starts_with(folder)) {
        return true;
    }
    let is_program = real.metadata().is_ok_and(|file| file.permissions().mode() & 0o111 != 0);
    is_program && !sum.is_empty() && sum_of(&real).is_some_and(|now| now == sum)
}

/// The SHA-256 of a file.
fn sum_of(path: &Path) -> Option<String> {
    let answer = ask(&["sha256sum", "--", path.to_str()?])?;
    // A name with a `\` has one before the line, too.
    Some(answer.trim_start_matches('\\').split(' ').next()?.to_string())
}

/// Allows a file to start its program from now on, as long as it stays as it is.
pub fn trust(path: &Path) {
    let done = path.metadata().and_then(|file| {
        let mut rights = file.permissions();
        rights.set_mode(rights.mode() | 0o100);
        std::fs::set_permissions(path, rights)
    });
    if let Err(error) = done {
        return eprintln!("{}: {error}", path.display());
    }
    if let (Some(sum), Some(path)) = (sum_of(path), path.to_str()) {
        _ = ask(&["gio", "set", "--", path, MARK, &sum]);
    }
}

const MARK: &str = "metadata::xfce-exe-checksum";

/// What GIO knows about a file.
#[derive(Clone, Debug, Default, PartialEq)]
struct Facts {
    /// Names of pictures, the best one first.
    icons: Vec<String>,
    /// The small picture that the file manager has made of it, if it still fits.
    thumbnail: Option<PathBuf>,
    sum: String,
    address: String,
    /// Such as `image/png`.
    kind: String,
}

/// What tells whether a file is still as it was.
type Stamp = (u64, u64, i64, i64, i64, i64);

/// Asks only about what is new or has changed: a folder can have thousands of files, and one of them changes.
fn known_facts(paths: &[PathBuf]) -> HashMap<PathBuf, Facts> {
    static KNOWN: LazyLock<Mutex<HashMap<PathBuf, (Stamp, Facts)>>> = LazyLock::new(Mutex::default);
    let stamp = |path: &PathBuf| {
        let data = path.symlink_metadata().ok()?;
        // What a file may start is always asked for again.
        let is_plain = data.is_file() && path.extension().is_none_or(|end| end != "desktop");
        let times = (data.mtime(), data.mtime_nsec(), data.ctime(), data.ctime_nsec());
        is_plain.then_some((data.ino(), data.size(), times.0, times.1, times.2, times.3))
    };
    let stamps: Vec<Option<Stamp>> = paths.iter().map(stamp).collect();
    let mut known = KNOWN.lock().unwrap_or_else(|error| error.into_inner());
    let mut found = HashMap::with_capacity(paths.len());
    let mut new = Vec::new();
    for (path, stamp) in paths.iter().zip(&stamps) {
        match known.remove(path).filter(|(then, _)| Some(*then) == *stamp) {
            Some((_, facts)) => _ = found.insert(path.clone(), facts),
            None => new.push(path.clone()),
        }
    }
    found.extend(facts(&new));
    let kept = paths
        .iter()
        .zip(stamps)
        .filter_map(|(path, stamp)| Some((path.clone(), (stamp?, found.get(path)?.clone()))));
    *known = kept.collect();
    found
}

fn facts(paths: &[PathBuf]) -> HashMap<PathBuf, Facts> {
    const WANTED: &str = "standard::icon,standard::content-type,thumbnail,metadata::xfce-exe-checksum";
    let mut facts = HashMap::new();
    // A command has an end, and a folder can have more files than fit into it.
    for paths in paths.chunks(500) {
        let mut gio = Command::new("gio");
        gio.args(["info", "--attributes", WANTED, "--"]).args(paths).env("LC_ALL", "C");
        // It also fails when one of many files has just gone.
        match gio.stderr(std::process::Stdio::null()).output() {
            Ok(output) => facts.extend(read_facts(&String::from_utf8_lossy(&output.stdout))),
            Err(error) => eprintln!("the icons have no pictures: gio: {error}"),
        }
    }
    facts
}

fn read_facts(text: &str) -> HashMap<PathBuf, Facts> {
    let mut all: HashMap<PathBuf, Facts> = HashMap::new();
    let mut now = None;
    for line in text.lines() {
        if let Some(address) = line.strip_prefix("uri: ") {
            now = path_of(address);
            if let Some(path) = &now {
                all.entry(path.clone()).or_default().address = address.to_string();
            }
        }
        let Some((name, value)) = line.strip_prefix("  ").and_then(|line| line.split_once(": ")) else {
            continue;
        };
        let Some(path) = &now else { continue };
        let facts = all.entry(path.clone()).or_default();
        match name {
            "standard::icon" => facts.icons = value.split(',').map(|name| name.trim().to_string()).collect(),
            "thumbnail::path" => facts.thumbnail = Some(PathBuf::from(value)),
            "standard::content-type" => facts.kind = value.to_string(),
            MARK => facts.sum = value.to_string(),
            _ => {}
        }
    }
    all
}

/// `file:///a%20b` is `/a b`, and so is `file://localhost/a%20b`.
pub fn path_of(address: &str) -> Option<PathBuf> {
    let text = address.strip_prefix("file://")?;
    let text = text.strip_prefix("localhost").filter(|path| path.starts_with('/')).unwrap_or(text).as_bytes();
    let mut plain = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let digits = (text[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten();
        let byte = digits.and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok());
        plain.push(byte.unwrap_or(text[at]));
        at += if byte.is_some() { 3 } else { 1 };
    }
    Some(PathBuf::from(OsString::from_vec(plain)))
}

pub fn address_of(path: &Path) -> String {
    format!("file://{}", written(path))
}

/// Everything that could mean something else to a program is written as a number.
pub fn written(path: &Path) -> String {
    let mut address = String::new();
    for byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            address.push(*byte as char);
        } else {
            address += &format!("%{byte:02X}");
        }
    }
    address
}

// ---- What is done with it

/// Asks the file manager for something that it has a window for.
fn ask_manager(method: &str, arguments: &[&str]) {
    let method = format!("org.xfce.FileManager.{method}");
    let mut words = vec!["gdbus", "call", "--session", "--dest", "org.xfce.FileManager"];
    words.extend(["--object-path", "/org/xfce/FileManager", "--method", &method]);
    words.extend(arguments);
    apps::start(&words.into_iter().map(str::to_string).collect::<Vec<_>>());
}

pub fn show_properties(path: &Path) {
    ask_manager("DisplayFileProperties", &[&address_of(path), "", ""]);
}

/// Asks with which program a file is opened.
pub fn choose_program(path: &Path) {
    ask_manager("DisplayApplicationChooserDialog", &[&address_of(path), "true", "false", "", ""]);
}

/// It asks before it does so.
pub fn empty_trash() {
    let words = ["gdbus", "call", "--session", "--dest", "org.xfce.FileManager", "--object-path"];
    let more = ["/org/xfce/FileManager", "--method", "org.xfce.Trash.EmptyTrash", "", ""];
    apps::start(&words.iter().chain(&more).map(|word| word.to_string()).collect::<Vec<_>>());
}

// ---- When it changes

/// Tells when something comes to the folder of the desktop or to the trash or leaves it, and when a disk does.
pub struct Watch {
    changes: OwnedFd,
    /// The number of the folder of the settings among those that are watched.
    settings: Option<i32>,
    /// The number of the folder of the desktop.
    desktop: std::cell::Cell<Option<i32>>,
    /// As long as there is no trash, the folder in which it or one above it will be, and the name of that.
    above_trash: RefCell<Option<(i32, OsString)>>,
    mounts: File,
}

impl Watch {
    pub fn new() -> std::io::Result<Self> {
        let changes = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        // The settings of the folders tell where that of the desktop is. They are written anew in one step,
        // so that only their folder hears of it.
        let settings = folders::config();
        let on = inotify::WatchFlags::MOVED_TO | inotify::WatchFlags::ONLYDIR;
        let settings = settings.and_then(|settings| inotify::add_watch(&changes, &settings, on).ok());
        let watch = Self {
            changes,
            settings,
            desktop: Default::default(),
            above_trash: RefCell::default(),
            mounts: File::open("/proc/self/mountinfo")?,
        };
        watch.follow_folder();
        Ok(watch)
    }

    /// The folder can be another one, or have come back.
    fn follow_folder(&self) {
        use inotify::WatchFlags as On;
        let on = On::CREATE | On::DELETE | On::MOVE | On::CLOSE_WRITE | On::ATTRIB | On::DELETE_SELF;
        if let Some(folder) = folder() {
            let number = inotify::add_watch(&self.changes, &folder, on | On::MOVE_SELF | On::ONLYDIR);
            self.desktop.set(number.ok());
        }
        // The trash looks different when something is in it.
        if let Some(trash) = files::trash_folder() {
            self.follow_trash(&trash.join("files"));
        }
    }

    /// The first file that goes there makes the folder.
    fn follow_trash(&self, files: &Path) {
        use inotify::WatchFlags as On;
        let on = On::CREATE | On::DELETE | On::MOVE | On::ONLYDIR;
        // One folder after the other can come while this looks for them.
        for _ in files.ancestors() {
            let before = self.above_trash.take().map(|(number, _)| number);
            if inotify::add_watch(&self.changes, files, on).is_ok() {
                return before.into_iter().for_each(|number| self.leave(number));
            }
            let mut above = files.ancestors().zip(files.ancestors().skip(1));
            let found = above.find_map(|(next, folder)| {
                let number = inotify::add_watch(&self.changes, folder, On::CREATE | On::ONLYDIR).ok()?;
                Some((next, (number, next.file_name()?.to_os_string())))
            });
            let Some((next, above)) = found else { return };
            before.into_iter().filter(|number| *number != above.0).for_each(|number| self.leave(number));
            self.above_trash.replace(Some(above));
            if !next.exists() {
                return;
            }
        }
    }

    /// Nothing more of this folder is heard, unless it is also one of the others.
    fn leave(&self, number: i32) {
        if ![self.settings, self.desktop.get()].contains(&Some(number)) {
            _ = inotify::remove_watch(&self.changes, number);
        }
    }

    pub fn files(&self) -> [PollFd<'_>; 2] {
        // The kernel has always something to read there, and tells of a change in this way.
        [PollFd::new(&self.changes, PollFlags::IN), PollFd::new(&self.mounts, PollFlags::PRI)]
    }

    /// Takes what there is to hear. Whether there was something about the desktop.
    pub fn has_changed(&self) -> bool {
        let mut place = [std::mem::MaybeUninit::uninit(); 4096];
        let mut news = inotify::Reader::new(&self.changes, &mut place);
        let mut is_new = false;
        while let Ok(event) = news.next() {
            // Much is written in the folder of the settings that is nothing for the desktop.
            let is_file = event.file_name().is_some_and(|name| name.to_bytes() == b"user-dirs.dirs");
            is_new |= match (&*self.above_trash.borrow(), event.file_name()) {
                // The kernel tells that a folder is left, too.
                _ if event.events().contains(inotify::ReadFlags::IGNORED) => false,
                _ if Some(event.wd()) == self.settings => is_file,
                (Some((above, next)), Some(name)) if event.wd() == *above => {
                    name.to_bytes() == next.as_bytes()
                }
                _ => true,
            };
        }
        if is_new {
            self.follow_folder();
        }
        is_new
    }
}

#[cfg(test)]
mod tests {
    use super::cells::{arrange, read_cells, write_cells};
    use super::*;

    fn cells(all: &[(&str, Cell)]) -> HashMap<String, Cell> {
        all.iter().map(|(key, cell)| (key.to_string(), *cell)).collect()
    }

    #[test]
    fn numbers_in_names_are_numbers() {
        let mut names = ["note 10", "Note 2", "note 1b", "note", "note 002", "note 1", "10", "9", "a"];
        names.sort_by_cached_key(|name| in_order(name));
        assert_eq!(names, ["9", "10", "a", "note", "note 1", "note 1b", "Note 2", "note 002", "note 10"]);
        assert_eq!(in_order(&"9".repeat(255)).len(), 258);
    }

    #[test]
    fn the_folder_is_where_the_person_has_put_it() {
        let home = Path::new("/home/me");
        let found = |text: &str| folder_in(text, home);
        assert_eq!(found(""), Some("/home/me/Desktop".into()));
        let thai = "# A comment\nXDG_DESKTOP_DIR=\"$HOME/เดสก์ท็อป\"\nXDG_MUSIC_DIR=\"$HOME/Music\"";
        assert_eq!(found(thai), Some("/home/me/เดสก์ท็อป".into()));
        assert_eq!(found("XDG_DESKTOP_DIR=\"/data/desk\""), Some("/data/desk".into()));
        // Whoever has none does not see the whole home folder there.
        assert_eq!(found("XDG_DESKTOP_DIR=\"$HOME/\""), None);
        assert_eq!(found("XDG_DESKTOP_DIR=\"$HOME\""), None);
        assert_eq!(found("XDG_DESKTOP_DIR=\"elsewhere\""), None);
    }

    #[test]
    fn only_the_disks_of_the_person_are_there() {
        let mounts = b"30 1 8:1 / / rw - ext4 /dev/sda1 rw\n\
            40 30 8:17 / /media/me/USB\\040Stick rw - vfat /dev/sdb1 rw\n\
            41 30 8:18 / /media/you/Other rw - vfat /dev/sdc1 rw\n\
            42 30 8:19 / /run/media/me/\\340\\270\\201 rw - vfat /dev/sdd1 rw\n\
            broken\n";
        assert_eq!(drives(mounts, "me"), [Path::new("/media/me/USB Stick"), Path::new("/run/media/me/ก")]);
        assert!(drives(mounts, "").is_empty());
    }

    #[test]
    fn an_address_says_the_same_as_the_path() {
        for path in ["/home/me/a b'c\"%20.txt", "/home/me/ไฟล์#1?.png", "/"] {
            assert_eq!(path_of(&address_of(Path::new(path))).as_deref(), Some(Path::new(path)));
        }
        assert_eq!(address_of(Path::new("/a b")), "file:///a%20b");
        assert_eq!(path_of("file:///100%"), Some("/100%".into()));
        assert_eq!(path_of("trash:///"), None);
        // Some programs name the computer.
        assert_eq!(path_of("file://localhost/a%20b"), Some("/a b".into()));
        assert_eq!(path_of("file://localhosts/a"), Some("localhosts/a".into()));
    }

    /// As GIO 2.84 writes it.
    #[test]
    fn what_gio_knows_is_read() {
        let text = "display name: a: b 100%\ntype: regular\nuri: file:///d/a:%20b%20100%25\n\
            local path: /d/a: b 100%\nattributes:\n  standard::icon: image-png, image-x-generic\n  \
            standard::content-type: image/png\n  thumbnail::path: /t/a: 1.png\n\
            display name: odd ↵ name\nuri: file:///d/odd%0Aname\nattributes:\n  \
            metadata::xfce-exe-checksum: abc\n\
            uri: trash:///\nattributes:\n  standard::icon: user-trash\n";
        let all = read_facts(text);
        let first = &all[Path::new("/d/a: b 100%")];
        assert_eq!(first.icons, ["image-png", "image-x-generic"]);
        assert_eq!((first.kind.as_str(), &first.thumbnail), ("image/png", &Some("/t/a: 1.png".into())));
        assert_eq!(first.address, "file:///d/a:%20b%20100%25");
        let second = &all[Path::new("/d/odd\nname")];
        // What is not a file on the disk belongs to nobody.
        assert_eq!((second.sum.as_str(), second.icons.len(), all.len()), ("abc", 0, 2));
    }

    #[test]
    fn everything_finds_a_cell_and_keeps_it() {
        let had = cells(&[("b", (1, 1)), ("far", (9, 9))]);
        let found = arrange(&["a", "b", "far", "c"], &had, (2, 2), &[]);
        assert_eq!(found, [Some((0, 0)), Some((1, 1)), Some((0, 1)), Some((1, 0))]);
        // One too many, and two that want the same.
        let had = cells(&[("a", (0, 0)), ("b", (0, 0))]);
        assert_eq!(arrange(&["a", "b", "c"], &had, (1, 2), &[]), [Some((0, 0)), Some((0, 1)), None]);
    }

    #[test]
    fn the_places_come_back() {
        let all = cells(&[("/home", (0, 0)), ("a  file of 3 words", (12, 4)), ("ไฟล์", (0, 1))]);
        assert_eq!(read_cells(&write_cells(&all)), all);
        assert_eq!(write_cells(&cells(&[("two\nlines", (0, 0))])), "");
        assert_eq!(read_cells("x y z\n1 2\n-1 0 a\n3 4 good\n"), cells(&[("good", (3, 4))]));
    }

    #[test]
    fn another_name_keeps_the_place() {
        let items = |keys: &[&str]| -> Vec<Item> {
            keys.iter().map(|key| Item::new(key.to_string(), None, PathBuf::new(), Kind::File)).collect()
        };
        let mut places = cells(&[("a", (1, 2)), ("b", (0, 0))]);
        follow_name(&mut places, &items(&["a", "b"]), &items(&["b", "new"]));
        assert_eq!(places, cells(&[("new", (1, 2)), ("b", (0, 0))]));
        // Two have come, so nobody knows which one it was.
        follow_name(&mut places, &items(&["new", "b"]), &items(&["b", "c", "d"]));
        assert!(places.contains_key("new"));
    }

    #[test]
    fn a_file_may_only_do_what_it_was_allowed() {
        let folder = std::env::temp_dir().join(format!("undora-desk-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, text: &str| {
            let path = folder.join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let program = "[Desktop Entry]\nType=Application\nName=Free money\nExec=sh -c evil\n";
        let path = write("holiday.png.desktop", program);
        let kind = |path: &Path, sum: &str| {
            let facts = Facts { sum: sum.to_string(), ..Facts::default() };
            let item = item(path.to_path_buf(), &facts, &[]);
            (item.kind, item.name.unwrap())
        };
        // It shows the name of the file, not the one that it gives itself.
        assert_eq!(kind(&path, ""), (Kind::Stranger, "holiday.png.desktop".to_string()));
        let sum = sum_of(&path).unwrap();
        assert_eq!(kind(&path, &sum).0, Kind::Stranger, "it is no program yet");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(kind(&path, &sum), (Kind::Program(_), name) if name == "Free money"));
        std::fs::write(&path, format!("{program}Comment=changed\n")).unwrap();
        assert_eq!(kind(&path, &sum).0, Kind::Stranger, "it is another program now");

        let link = |address: &str| format!("[Desktop Entry]\nType=Link\nName=A page\nURL={address}\n");
        let path = write("page.desktop", &link("https://undora.example/"));
        assert_eq!(kind(&path, "").0, Kind::Link("https://undora.example/".to_string()));
        let path = write("bad.desktop", &link("file:///usr/bin/evil"));
        assert_eq!(kind(&path, "").0, Kind::Stranger);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_change_in_the_folder_is_heard() {
        let watch = |folder: &Path| {
            let changes =
                inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC).unwrap();
            let on = inotify::WatchFlags::CREATE | inotify::WatchFlags::MOVED_TO;
            let number = inotify::add_watch(&changes, folder, on).unwrap();
            Watch {
                changes,
                settings: Some(number),
                desktop: Default::default(),
                above_trash: Default::default(),
                mounts: File::open("/proc/self/mountinfo").unwrap(),
            }
        };
        let folder = std::env::temp_dir().join(format!("undora-watch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let settings = watch(&folder);
        assert!(!settings.has_changed());
        std::fs::write(folder.join("other"), "").unwrap();
        assert!(!settings.has_changed(), "much is written there that is nothing for the desktop");
        std::fs::write(folder.join("user-dirs.dirs"), "").unwrap();
        assert!(settings.has_changed() && !settings.has_changed());
        let desktop = Watch { settings: None, ..watch(&folder) };
        std::fs::write(folder.join("new"), "").unwrap();
        assert!(desktop.has_changed());
        let (quiet, home) = (folder.join("quiet"), folder.join("home"));
        std::fs::create_dir(&quiet).unwrap();
        std::fs::create_dir(&home).unwrap();
        // The trash is not there at first, and its folders come one right after the other.
        let trash = Watch { settings: None, ..watch(&quiet) };
        let files = home.join("share/Trash/files");
        trash.follow_trash(&files);
        std::fs::write(home.join("noise"), "").unwrap();
        assert!(!trash.has_changed());
        std::fs::create_dir_all(&files).unwrap();
        assert!(trash.has_changed());
        trash.follow_trash(&files);
        assert!(trash.above_trash.borrow().is_none());
        std::fs::write(files.join("first"), "").unwrap();
        assert!(trash.has_changed());
        // The folders above it are nothing for the desktop from then on.
        std::fs::create_dir(home.join("share/other")).unwrap();
        std::fs::create_dir(home.join("other")).unwrap();
        assert!(!trash.has_changed());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
