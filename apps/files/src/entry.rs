//! What is in a folder, in the trash or among what was found, and its order.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use plumora_files::{Lying, Trashed, as_people_read, halves, title};
use plumora_look::settings::FileOrder as Order;

/// What a side of the window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Folder(PathBuf),
    Trash,
    /// Everything in this folder and below it whose name has these words.
    Found(PathBuf, String),
}

impl Place {
    /// The folder into which something new comes. Nothing for the trash.
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::Folder(folder) | Self::Found(folder, _) => Some(folder),
            Self::Trash => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Which one it is: its name in a folder, or else its whole place.
    pub key: OsString,
    pub name: OsString,
    /// What people read.
    pub title: String,
    pub path: PathBuf,
    /// Also a link to one.
    pub is_folder: bool,
    pub is_link: bool,
    pub size: u64,
    pub time: Option<SystemTime>,
    /// Where it was, for what is in the trash.
    pub trashed: Option<Trashed>,
    /// In which folder it was found, or from where it came.
    pub note: String,
}

impl Entry {
    fn new(path: PathBuf, name: OsString, key: OsString) -> Self {
        let own = fs::symlink_metadata(&path).ok();
        let is_link = own.as_ref().is_some_and(fs::Metadata::is_symlink);
        // A link that leads nowhere is still something that can be put away.
        let is = if is_link { fs::metadata(&path).ok().or(own) } else { own };
        Self {
            title: title(&name),
            is_folder: is.as_ref().is_some_and(fs::Metadata::is_dir),
            is_link,
            size: is.as_ref().map_or(0, MetadataExt::size),
            time: is.and_then(|is| is.modified().ok()),
            trashed: None,
            note: String::new(),
            key,
            name,
            path,
        }
    }

    pub fn of_folder(folder: &Path, name: OsString) -> Self {
        Self::new(folder.join(&name), name.clone(), name)
    }

    pub fn found(path: PathBuf, below: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_os_string();
        let above = path.parent().and_then(|above| above.strip_prefix(below).ok()).unwrap_or(Path::new(""));
        let note = title(above.as_os_str());
        Self { note, ..Self::new(path.clone(), name, path.into()) }
    }

    pub fn of_trash(lying: Lying) -> Self {
        let path = lying.what.file().to_path_buf();
        let note = lying.what.from.parent().map(|above| title(above.as_os_str())).unwrap_or_default();
        let time = lying.time.and_then(|time| time.to_zoned_datetime(plumora_look::words::zone()).ok());
        let since = time.and_then(|time| u64::try_from(time.timestamp().as_second()).ok());
        let time = since.map(|since| SystemTime::UNIX_EPOCH + Duration::from_secs(since));
        let own = Self::new(path.clone(), lying.name, path.into());
        Self { note, time: time.or(own.time), trashed: Some(lying.what), ..own }
    }

    pub fn is_hidden(&self) -> bool {
        self.name.as_bytes().starts_with(b".")
    }

    /// The end of its name in small letters, without the dot.
    pub fn end(&self) -> String {
        if self.is_folder {
            return String::new();
        }
        halves(&self.name).1.to_string_lossy().trim_start_matches('.').to_lowercase()
    }
}

pub fn read(folder: &Path) -> io::Result<Vec<Entry>> {
    Ok(fs::read_dir(folder)?.flatten().map(|entry| Entry::of_folder(folder, entry.file_name())).collect())
}

/// The folders first, and what is the same by the name.
pub fn sort(all: &mut [Entry], order: Order, is_turned: bool) {
    all.sort_by_cached_key(|entry| Sorted {
        is_file: !entry.is_folder,
        end: if order == Order::Kind { entry.end() } else { String::new() },
        time: entry.time.filter(|_| order == Order::Time),
        size: if order == Order::Size { entry.size } else { 0 },
        title: entry.title.clone(),
        key: entry.key.clone(),
        is_turned,
    });
}

#[derive(PartialEq, Eq)]
struct Sorted {
    is_file: bool,
    end: String,
    time: Option<SystemTime>,
    size: u64,
    title: String,
    key: OsString,
    is_turned: bool,
}

impl Ord for Sorted {
    fn cmp(&self, other: &Self) -> Ordering {
        let first = self.end.cmp(&other.end).then(other.time.cmp(&self.time)).then(other.size.cmp(&self.size));
        let by_name = || as_people_read(&self.title, &other.title).then_with(|| self.key.cmp(&other.key));
        let order = first.then_with(by_name);
        let order = if self.is_turned { order.reverse() } else { order };
        self.is_file.cmp(&other.is_file).then(order)
    }
}

impl PartialOrd for Sorted {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Whether the words are in this name, in any order.
pub fn is_wanted(name: &OsStr, words: &[String]) -> bool {
    let name = name.to_string_lossy().to_lowercase();
    words.iter().all(|word| name.contains(word))
}

pub fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::time::{Duration, SystemTime};

    use super::{is_wanted, read, sort, words_of};
    use plumora_look::settings::FileOrder as Order;

    use crate::testing::Disk;

    #[test]
    fn a_folder_is_read_and_sorted() {
        let disk = Disk::new("entry");
        for (name, size, age) in [("b10.txt", 5, 1), ("b9.png", 9, 3), (".hidden", 1, 2)] {
            fs::write(disk.path(name), vec![0; size]).unwrap();
            let time = SystemTime::now() - Duration::from_secs(age * 100);
            fs::File::options().write(true).open(disk.path(name)).unwrap().set_modified(time).unwrap();
        }
        fs::create_dir(disk.path("z")).unwrap();
        symlink("z", disk.path("link")).unwrap();
        symlink("/none", disk.path("broken")).unwrap();
        let mut all = read(&disk.0).unwrap();
        let mut by = |order, is_turned| {
            sort(&mut all, order, is_turned);
            all.iter()
                .filter(|it| !it.is_hidden() && it.title != "broken")
                .map(|it| it.title.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(by(Order::Name, false), ["link", "z", "b9.png", "b10.txt"]);
        assert_eq!(by(Order::Name, true), ["z", "link", "b10.txt", "b9.png"]);
        assert_eq!(by(Order::Size, false)[2..], ["b9.png", "b10.txt"]);
        assert_eq!(by(Order::Time, false)[2..], ["b10.txt", "b9.png"]);
        assert_eq!(by(Order::Kind, false)[2..], ["b9.png", "b10.txt"]);
        let broken = all.iter().find(|it| it.title == "broken").unwrap();
        assert!(broken.is_link && !broken.is_folder);
        assert!(read(&disk.path("none")).is_err());
    }

    #[test]
    fn words_are_found_in_any_order() {
        let is = |name: &str, text: &str| is_wanted(name.as_ref(), &words_of(text));
        assert!(is("Trip to ROME.jpg", "rome trip") && is("รายงานประจำปี.docx", "ประจำ"));
        assert!(!is("Trip.jpg", "trip rome"));
    }
}
