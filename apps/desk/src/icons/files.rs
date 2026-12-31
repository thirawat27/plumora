//! What is in the desktop folder.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use plumora_look::programs::{Program, named_folder, own_folder, text_of};

/// More are never read. Nobody finds anything among so many.
const MOST: usize = 5000;
const LARGEST: u64 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File,
    /// A file that starts a program.
    Program(Box<Program>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: OsString,
    /// What people read.
    pub title: String,
    pub kind: Kind,
    /// When it was changed last.
    pub time: Option<SystemTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Name,
    Kind,
    /// The last one first.
    Time,
}

/// The folder on the desktop, by `user-dirs.dirs`. Somebody who wants none has the home folder there, and then there is
/// nothing.
pub fn folder(variable: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute())?;
    let named = names(variable).and_then(|file| text_of(&file, LARGEST)).unwrap_or_default();
    let folder = named_folder(&named, "DESKTOP", &home).unwrap_or_else(|| home.join("Desktop"));
    (folder.components().ne(home.components())).then_some(folder)
}

/// The file that says it.
pub fn names(variable: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    Some(own_folder(variable, "XDG_CONFIG_HOME", ".config")?.join("user-dirs.dirs"))
}

/// In the order of their names, the folders first. Those that begin with a dot are hidden everywhere.
pub fn read(folder: &Path, languages: &[String]) -> io::Result<Vec<File>> {
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let all = fs::read_dir(folder)?.flatten().map(|entry| entry.file_name());
    let all = all.filter(|name| !name.as_bytes().starts_with(b".")).take(MOST);
    let mut files: Vec<File> = all.map(|name| file(folder, name, &languages)).collect();
    sort(&mut files, Order::Name);
    Ok(files)
}

fn file(folder: &Path, name: OsString, languages: &[&str]) -> File {
    let path = folder.join(&name);
    // A link that leads nowhere is still something that can be put away.
    let known = fs::metadata(&path).or_else(|_| fs::symlink_metadata(&path)).ok();
    let kind = match &known {
        Some(known) if known.is_dir() => Kind::Folder,
        // Somebody could send a program that looks like a letter. Only a file that may run is shown as one.
        Some(known) if known.mode() & 0o111 != 0 && path.extension() == Some(OsStr::new("desktop")) => {
            Program::read(&path, languages).map_or(Kind::File, |program| Kind::Program(Box::new(program)))
        }
        _ => Kind::File,
    };
    let title = match &kind {
        Kind::Program(program) => program.name.clone(),
        _ => title(&name),
    };
    File { title, kind, time: known.and_then(|known| known.modified().ok()), name }
}

/// Without signs that would break a line or turn the order of the others.
fn title(name: &OsStr) -> String {
    let is_odd = |sign: char| sign.is_control() || matches!(sign, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    name.to_string_lossy().chars().map(|sign| if is_odd(sign) { '\u{fffd}' } else { sign }).collect()
}

pub fn sort(files: &mut [File], order: Order) {
    let first = |file: &File| file.kind != Kind::Folder;
    let end = |file: &File| Path::new(&file.name).extension().map(OsStr::to_ascii_lowercase);
    files.sort_by(|one, other| {
        let by = match order {
            Order::Name => Ordering::Equal,
            Order::Kind => end(one).cmp(&end(other)),
            Order::Time => other.time.cmp(&one.time),
        };
        let folders = if order == Order::Time { Ordering::Equal } else { first(one).cmp(&first(other)) };
        folders.then(by).then_with(|| as_people_read(&one.title, &other.title)).then_with(|| one.name.cmp(&other.name))
    });
}

/// `a2` comes before `a10`, and `B` between `a` and `c`.
fn as_people_read(one: &str, other: &str) -> Ordering {
    let (one, other) = (one.to_lowercase(), other.to_lowercase());
    let (mut one, mut other) = (one.as_str(), other.as_str());
    loop {
        let (Some(first), Some(second)) = (one.chars().next(), other.chars().next()) else {
            return one.len().cmp(&other.len());
        };
        if first.is_ascii_digit() && second.is_ascii_digit() {
            let (left, right) = (number(&mut one), number(&mut other));
            let order = left.len().cmp(&right.len()).then_with(|| left.cmp(right));
            if order.is_ne() {
                return order;
            }
            continue;
        }
        if first != second {
            return first.cmp(&second);
        }
        (one, other) = (&one[first.len_utf8()..], &other[second.len_utf8()..]);
    }
}

/// Takes the number at the beginning, without the zeros in front of it.
fn number<'a>(text: &mut &'a str) -> &'a str {
    let end = text.find(|sign: char| !sign.is_ascii_digit()).unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    *text = rest;
    digits.trim_start_matches('0')
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::ffi::{OsStr, OsString};
    use std::fs::{self, Permissions};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::{Kind, Order, as_people_read, folder, read, sort};
    use crate::icons::testing::Disk;

    #[test]
    fn the_folder_is_the_one_that_somebody_has_chosen() {
        let disk = Disk::new("user-dirs");
        let of = |text: Option<&str>| {
            fs::create_dir_all(disk.path(".config")).unwrap();
            let file = disk.path(".config/user-dirs.dirs");
            text.map_or_else(|| _ = fs::remove_file(&file), |text| fs::write(&file, text).unwrap());
            folder(&|name| (name == "HOME").then(|| OsString::from(&disk.0)))
        };
        assert_eq!(of(None), Some(disk.path("Desktop")));
        assert_eq!(of(Some("XDG_DESKTOP_DIR=\"$HOME/เดสก์ท็อป\"\n")), Some(disk.path("เดสก์ท็อป")));
        assert_eq!(of(Some("XDG_DESKTOP_DIR=\"$HOME/\"\n")), None);
        assert_eq!(folder(&|_| None), None);
    }

    #[test]
    fn everything_in_the_folder_is_there_but_what_is_hidden() {
        let disk = Disk::new("read");
        for name in ["b.txt", ".hidden", "a10", "a9", "รายงาน.docx", "日本語.pdf"] {
            fs::write(disk.path(name), "").unwrap();
        }
        fs::create_dir(disk.path("z")).unwrap();
        symlink("/none", disk.path("broken")).unwrap();
        fs::write(disk.0.join(OsStr::from_bytes(b"x\xff\n")), "").unwrap();
        let entry = "[Desktop Entry]\nType=Application\nName=Web\nName[th]=เว็บ\nExec=true\n";
        for (name, mode) in [("web.desktop", 0o755), ("letter.desktop", 0o644)] {
            fs::write(disk.path(name), entry).unwrap();
            fs::set_permissions(disk.path(name), Permissions::from_mode(mode)).unwrap();
        }
        let files = read(&disk.0, &["th".to_string()]).unwrap();
        let titles: Vec<&str> = files.iter().map(|file| file.title.as_str()).collect();
        let wanted = [
            "z",
            "a9",
            "a10",
            "b.txt",
            "broken",
            "letter.desktop",
            "x\u{fffd}\u{fffd}",
            "รายงาน.docx",
            "เว็บ",
            "日本語.pdf",
        ];
        assert_eq!(titles, wanted);
        assert_eq!(files.iter().filter(|file| matches!(file.kind, Kind::Program(_))).count(), 1);
        assert!(read(&disk.path("none"), &[]).is_err());
    }

    #[test]
    fn they_can_be_sorted() {
        let disk = Disk::new("sort");
        for (name, age) in [("b.txt", 1), ("a.png", 3), ("c.PNG", 2)] {
            let file = fs::File::create(disk.path(name)).unwrap();
            file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age * 100)).unwrap();
        }
        let mut files = read(&disk.0, &[]).unwrap();
        let mut by = |order| {
            sort(&mut files, order);
            files.iter().map(|file| file.title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(by(Order::Kind), ["a.png", "c.PNG", "b.txt"]);
        assert_eq!(by(Order::Time), ["b.txt", "c.PNG", "a.png"]);
        assert_eq!(by(Order::Name), ["a.png", "b.txt", "c.PNG"]);
    }

    #[test]
    fn numbers_count_as_numbers() {
        for (one, other) in [("a2", "a10"), ("a", "B"), ("a", "ab"), ("007b", "8"), ("1a", "01b"), ("", "a")] {
            assert_eq!(as_people_read(one, other), Ordering::Less, "{one} {other}");
            assert_eq!(as_people_read(other, one), Ordering::Greater, "{one} {other}");
        }
        assert_eq!(as_people_read("A01", "a1"), Ordering::Equal);
    }
}
