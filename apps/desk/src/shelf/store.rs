//! What lies on the shelf. Files stay where they are and only their places are kept. Texts and pictures are saved in the
//! private folder of the shelf, and go with their place on it.

use std::env::var_os;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use plumora_base::{clean_to, complain, escaped, unescaped, write_whole};
use plumora_files::numbered;
use plumora_look::programs::{own_folder, text_of};
use plumora_look::surface::Thing;

/// Nobody finds anything among more of them.
const MOST: usize = 200;
/// Of the list.
const LARGEST: u64 = 4 << 20;
/// So many letters of a text are shown, and so many are in the name of its file.
const SHOWN: usize = 160;
const IN_NAME: usize = 32;
const LIST: &str = ".list";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Text,
    Picture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub path: PathBuf,
    pub kind: Kind,
    /// The name of a file, or how a text begins.
    pub title: String,
}

/// What somebody has found at the place of an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct There {
    pub is_folder: bool,
    pub time: Option<SystemTime>,
}

#[derive(Debug, Default)]
pub struct Store {
    /// Nothing for somebody without a home folder.
    folder: Option<PathBuf>,
    pub items: Vec<Item>,
}

pub fn folder_of_session() -> Option<PathBuf> {
    let folder = own_folder(&|name| var_os(name), "XDG_STATE_HOME", ".local/state");
    Some(folder?.join("plumora/shelf"))
}

impl Store {
    pub fn from(folder: Option<PathBuf>) -> Self {
        let list = folder.as_ref().and_then(|folder| text_of(&folder.join(LIST), LARGEST)).unwrap_or_default();
        let read = |line: &str| {
            let (kind, path) = line.split_once(' ')?;
            let kind = match kind {
                "file" => Kind::File,
                "text" => Kind::Text,
                "picture" => Kind::Picture,
                _ => return None,
            };
            let path = PathBuf::from(unescaped(path));
            path.is_absolute().then(|| Item::new(path, kind))
        };
        let items = list.lines().filter_map(read).take(MOST).collect();
        Self { folder, items }
    }

    /// Those that lie there already stay where they are. Says how many are new.
    pub fn add_files(&mut self, files: Vec<PathBuf>) -> usize {
        let before = self.items.len();
        for path in files {
            if path.is_absolute() && self.items.len() < MOST && !self.items.iter().any(|item| item.path == path) {
                self.items.push(Item::new(path, Kind::File));
            }
        }
        self.keep();
        self.items.len() - before
    }

    /// `names` are for the file of a text without words, and for that of a picture.
    pub fn add_thing(&mut self, thing: &Thing, names: (&str, &str)) -> io::Result<()> {
        let folder = self.folder.clone().filter(|_| self.items.len() < MOST).ok_or(ErrorKind::QuotaExceeded)?;
        let (name, kind, bytes) = match thing {
            Thing::Text(text) => (name_of(text, names.0), Kind::Text, text.as_bytes()),
            Thing::Picture(bytes, end) => (format!("{}.{end}", names.1), Kind::Picture, &**bytes),
        };
        DirBuilder::new().recursive(true).mode(0o700).create(&folder)?;
        let path = save(&folder, OsStr::new(&name), bytes)?;
        self.items.push(Item::new(path, kind));
        self.keep();
        Ok(())
    }

    /// The files of somebody stay. Only what was saved for the shelf goes.
    pub fn remove(&mut self, keys: &[OsString]) {
        let (gone, stay) = self.items.drain(..).partition(|item| keys.iter().any(|key| key == item.key()));
        self.items = stay;
        let gone: Vec<Item> = gone;
        for item in gone.iter().filter(|item| item.is_own()) {
            if let Err(error) = fs::remove_file(&item.path)
                && error.kind() != ErrorKind::NotFound
            {
                complain!("plumora-desk: {}: {error}", item.path.display());
            }
        }
        self.keep();
    }

    pub fn is_full(&self) -> bool {
        self.items.len() >= MOST
    }

    pub fn keys(&self) -> Vec<OsString> {
        self.items.iter().map(|item| item.key().to_os_string()).collect()
    }

    pub fn item(&self, key: &OsStr) -> Option<&Item> {
        self.items.iter().find(|item| item.key() == key)
    }

    fn keep(&self) {
        let Some(folder) = &self.folder else { return };
        let line = |item: &Item| {
            let kind = match item.kind {
                Kind::File => "file",
                Kind::Text => "text",
                Kind::Picture => "picture",
            };
            format!("{kind} {}\n", escaped(item.key()))
        };
        let text: String = self.items.iter().map(line).collect();
        let made = DirBuilder::new().recursive(true).mode(0o700).create(folder);
        if let Err(error) = made.and_then(|()| write_whole(&folder.join(LIST), text.as_bytes())) {
            complain!("plumora-desk: what lies on the shelf is not kept: {error}");
        }
    }
}

impl Item {
    fn new(path: PathBuf, kind: Kind) -> Self {
        let name = || path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let text = (kind == Kind::Text).then(|| beginning(&path)).filter(|text| !text.is_empty());
        let title = text.unwrap_or_else(name);
        Self { path, kind, title }
    }

    /// For the list of those that are chosen.
    pub fn key(&self) -> &OsStr {
        self.path.as_os_str()
    }

    /// Whether it lies in the folder of the shelf.
    pub fn is_own(&self) -> bool {
        self.kind != Kind::File
    }

    /// For programs that want no file. It is read anew, as somebody may have changed it.
    pub fn thing(&self) -> Option<Thing> {
        let bytes = self.is_own().then(|| fs::read(&self.path).ok()).flatten()?;
        match self.kind {
            Kind::Picture => {
                let end = self.path.extension()?.to_str()?;
                let known = ["png", "jpg", "webp", "gif", "svg", "bmp"].into_iter().find(|known| *known == end)?;
                Some(Thing::Picture(bytes.into(), known))
            }
            _ => Some(Thing::Text(String::from_utf8_lossy(&bytes).into())),
        }
    }

    pub fn text(&self) -> Option<String> {
        match self.thing().filter(|_| self.kind == Kind::Text)? {
            Thing::Text(text) => Some(text.to_string()),
            Thing::Picture(..) => None,
        }
    }
}

/// Nothing for what is not there any more.
pub fn there(path: &Path) -> Option<There> {
    let is = fs::metadata(path).ok()?;
    Some(There { is_folder: is.is_dir(), time: is.modified().ok() })
}

fn beginning(path: &Path) -> String {
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|file| file.take(4 * SHOWN as u64).read_to_end(&mut bytes));
    if read.is_err() {
        return String::new();
    }
    // The last letter may be cut.
    clean_to(String::from_utf8_lossy(&bytes).trim_end_matches('\u{FFFD}'), SHOWN)
}

/// Out of the first words, without what some disks do not know in a name.
fn name_of(text: &str, without: &str) -> String {
    let first: String = text.chars().take(4 * SHOWN).collect();
    let can_be = |sign: char| if "/\\:*?\"<>|".contains(sign) { ' ' } else { sign };
    let words = clean_to(&first.chars().map(can_be).collect::<String>(), IN_NAME);
    let words = words.trim_matches(['.', ' ']);
    format!("{}.txt", if words.is_empty() { without } else { words })
}

/// Under the first of these names that nothing has.
fn save(folder: &Path, name: &OsStr, bytes: &[u8]) -> io::Result<PathBuf> {
    let mut number = 1;
    loop {
        let path = folder.join(numbered(name, number));
        match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(bytes) {
                    _ = fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use plumora_look::surface::Thing;

    use super::{Kind, Store, name_of, there};
    use crate::testing::Disk;

    const NAMES: (&str, &str) = ("Text", "Picture");

    #[test]
    fn everything_is_there_the_next_time() {
        let disk = Disk::new("shelf-store");
        let folder = disk.path("shelf");
        let mut store = Store::from(Some(folder.clone()));
        let files = ["a b", "ก"].map(|name| disk.path(name)).to_vec();
        assert_eq!((store.add_files(files.clone()), store.add_files(files)), (2, 0));
        assert_eq!(store.add_files(vec!["not/whole".into()]), 0);
        store.add_thing(&Thing::Text("Hello:\nyou".into()), NAMES).unwrap();
        store.add_thing(&Thing::Text("Hello:\nyou".into()), NAMES).unwrap();
        store.add_thing(&Thing::Picture([1, 2].into(), "png"), NAMES).unwrap();
        let again = Store::from(Some(folder.clone()));
        assert_eq!(again.items, store.items);
        let titles: Vec<_> = again.items.iter().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, ["a b", "ก", "Hello: you", "Hello: you", "Picture.png"]);
        assert!(folder.join("Hello you 2.txt").exists());
        assert_eq!(again.items[2].thing(), Some(Thing::Text("Hello:\nyou".into())));
        assert_eq!(again.items[4].thing(), Some(Thing::Picture([1, 2].into(), "png")));
        assert_eq!(again.items[0].thing(), None);
        // Nobody else can read it.
        assert_eq!(fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[test]
    fn only_what_was_saved_for_it_is_deleted() {
        let disk = Disk::new("shelf-remove");
        fs::write(disk.path("mine"), "").unwrap();
        let mut store = Store::from(Some(disk.path("shelf")));
        store.add_files(vec![disk.path("mine")]);
        store.add_thing(&Thing::Text("short".into()), NAMES).unwrap();
        let text = store.items[1].path.clone();
        assert!(there(&text).is_some_and(|is| !is.is_folder));
        store.remove(&store.keys());
        assert!(store.items.is_empty() && there(&text).is_none() && there(&disk.path("mine")).is_some());
        assert!(Store::from(Some(disk.path("shelf"))).items.is_empty());
    }

    #[test]
    fn without_a_home_nothing_is_saved() {
        let mut store = Store::from(None);
        assert!(store.add_thing(&Thing::Text("a".into()), NAMES).is_err());
        assert_eq!((store.add_files(vec!["/a".into()]), store.items[0].kind), (1, Kind::File));
    }

    #[test]
    fn a_text_gives_a_name_that_every_disk_knows() {
        assert_eq!(name_of("  a/b: \"c\"\nd ", "Text"), "a b c d.txt");
        assert_eq!(name_of("..\n", "Text"), "Text.txt");
        assert_eq!(name_of(&"x".repeat(99), "Text").len(), 36);
    }
}
