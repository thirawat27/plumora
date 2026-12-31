//! What the disk knows of the person: the name, the folders, and the files that were used last. All of it is read beside
//! the program, because a home folder can be on another computer that does not answer.

use std::env::var_os;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use plumora_look::Picture;
use plumora_look::programs::text_of;

use crate::pictures::{FOLDER, FOLDERS, HOME};

/// No list of files is longer.
const LARGEST: u64 = 8 << 20;
/// More recent files than this nobody reads.
const MOST_RECENT: usize = 40;
const MOST_MARKS: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disk {
    /// The person, as the computer calls them.
    pub user: String,
    pub places: Vec<Place>,
    /// The last one first.
    pub recent: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub path: PathBuf,
    /// Nothing for the home folder, which is not known by its name.
    pub title: Option<String>,
    pub picture: Picture,
}

/// The answer comes once.
pub fn read() -> Option<Receiver<Disk>> {
    let (tell, told) = channel();
    let beside = thread::Builder::new().name("disk".into()).stack_size(256 << 10);
    // Nobody waits for it when the menu is closed again.
    beside.spawn(move || _ = tell.send(Disk::read(&|name| var_os(name)))).ok()?;
    Some(told)
}

/// A folder of the person that a variable names, or else this one in the home folder.
pub fn own_folder(variable: &dyn Fn(&str) -> Option<OsString>, name: &str, usual: &str) -> Option<PathBuf> {
    let path = |name| variable(name).map(PathBuf::from).filter(|path| path.is_absolute());
    path(name).or_else(|| Some(path("HOME")?.join(usual)))
}

impl Disk {
    fn read(variable: &dyn Fn(&str) -> Option<OsString>) -> Self {
        let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute());
        let user = ["USER", "LOGNAME"].iter().find_map(|name| variable(name)?.into_string().ok()).unwrap_or_default();
        let users = text_of(Path::new("/etc/passwd"), LARGEST).unwrap_or_default();
        let user = whole_name(&users, &user).unwrap_or(user);
        let Some(home) = home else { return Self { user, ..Self::default() } };
        let choices = own_folder(variable, "XDG_CONFIG_HOME", ".config").unwrap_or_else(|| home.join(".config"));
        let data = own_folder(variable, "XDG_DATA_HOME", ".local/share").unwrap_or_else(|| home.join(".local/share"));
        let named = text_of(&choices.join("user-dirs.dirs"), LARGEST).unwrap_or_default();
        let mut places = vec![Place { path: home.clone(), title: None, picture: HOME }];
        for (word, usual, picture) in FOLDERS {
            let path = named_folder(&named, word, &home).unwrap_or_else(|| home.join(usual));
            add(&mut places, path, None, picture);
        }
        let marks = text_of(&choices.join("gtk-3.0/bookmarks"), LARGEST).unwrap_or_default();
        for line in marks.lines().take(MOST_MARKS) {
            let (address, title) = line.split_once(' ').map_or((line, None), |(address, title)| (address, Some(title)));
            if let Some(path) = path_of(address) {
                add(&mut places, path, title.map(str::to_string), FOLDER);
            }
        }
        let recent = text_of(&data.join("recently-used.xbel"), LARGEST).unwrap_or_default();
        let recent = recently_used(&recent).into_iter().filter(|path| path.exists()).take(MOST_RECENT).collect();
        Self { user, places, recent }
    }
}

fn add(places: &mut Vec<Place>, path: PathBuf, title: Option<String>, picture: Picture) {
    let title = title.or_else(|| Some(path.file_name()?.to_string_lossy().into_owned()));
    if path.is_dir() && !places.iter().any(|known| known.path == path) {
        places.push(Place { path, title, picture });
    }
}

/// The name of a person in the list of users, which has it only on some computers.
fn whole_name(users: &str, user: &str) -> Option<String> {
    let line = users.lines().find(|line| line.split(':').next() == Some(user) && !user.is_empty())?;
    let name = line.split(':').nth(4)?.split(',').next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// From a line such as `XDG_MUSIC_DIR="$HOME/Music"`.
fn named_folder(text: &str, word: &str, home: &Path) -> Option<PathBuf> {
    let is_it = |line: &&str| line.trim_start().strip_prefix("XDG_").is_some_and(|it| it.starts_with(word));
    let line = text.lines().find(is_it)?;
    let (name, folder) = line.split_once('=')?;
    let folder = folder.trim().trim_matches('"');
    if name.trim() != format!("XDG_{word}_DIR") {
        return None;
    }
    match folder.strip_prefix("$HOME") {
        Some(inside) => Some(home.join(inside.trim_start_matches('/'))),
        None => Some(PathBuf::from(folder)).filter(|path| path.is_absolute()),
    }
}

/// The file of an address such as `file:///home/a%20b`.
fn path_of(address: &str) -> Option<PathBuf> {
    let path = address.strip_prefix("file://")?;
    // The name of a computer can stand before it.
    let path = &path[path.find('/')?..];
    let (mut bytes, mut rest) = (Vec::new(), path.as_bytes());
    while let [first, after @ ..] = rest {
        let sign = after.get(..2).filter(|_| *first == b'%');
        let sign = sign.and_then(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok());
        bytes.push(sign.unwrap_or(*first));
        rest = if sign.is_some() { &after[2..] } else { after };
    }
    (!bytes.contains(&0)).then(|| OsString::from_vec(bytes).into())
}

/// The files in the list that all programs share, the last one first.
fn recently_used(text: &str) -> Vec<PathBuf> {
    let mut found: Vec<(&str, PathBuf)> = Vec::new();
    for mark in text.split("<bookmark").skip(1) {
        let Some((mark, _)) = mark.split_once('>') else { continue };
        let value = |name: &str| {
            let (_, after) = mark.split_once(name)?;
            after.split_once('"').map(|(value, _)| value)
        };
        let Some(path) = value(" href=\"").and_then(|address| path_of(&unescaped(address))) else { continue };
        // The times are written so that a later one is also the larger text.
        let time = [" visited=\"", " modified=\""].into_iter().filter_map(value).max().unwrap_or_default();
        found.push((time, path));
    }
    found.sort_by(|(one, _), (other, _)| other.cmp(one));
    found.into_iter().map(|(_, path)| path).collect()
}

fn unescaped(text: &str) -> String {
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"");
    text.replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    use super::{Disk, path_of, recently_used, whole_name};

    #[test]
    fn folders_have_the_names_that_the_person_sees() {
        let home = std::env::temp_dir().join(format!("plumora-menu-disk-{}", std::process::id()));
        for folder in [".config/gtk-3.0", "เอกสาร", "Music", "my work", ".local/share"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        fs::write(home.join("a & b.txt"), "").unwrap();
        // Downloads are switched off, and the pictures are gone.
        let named =
            "# x\nXDG_DOCUMENTS_DIR=\"$HOME/เอกสาร\"\nXDG_DOWNLOAD_DIR=\"$HOME/\"\nXDG_PICTURES_DIR=\"/none\"\n";
        fs::write(home.join(".config/user-dirs.dirs"), named).unwrap();
        let mark = format!("file://{}/my%20work Work\nsftp://other/a\nfile:///none\n", home.display());
        fs::write(home.join(".config/gtk-3.0/bookmarks"), mark).unwrap();
        let mark = |name: &str, time| {
            format!("<bookmark href=\"file://{}/{name}\" added=\"1\" visited=\"{time}\">\n", home.display())
        };
        let recent = mark("a%20&amp;%20b.txt", "2026-12-30T10:00:00Z") + &mark("gone.txt", "2026-12-31T10:00:00Z");
        fs::write(home.join(".local/share/recently-used.xbel"), recent).unwrap();
        let own = OsString::from(&home);
        let disk = Disk::read(&|name| match name {
            "HOME" => Some(own.clone()),
            "USER" => Some("nobody-has-this-name".into()),
            _ => None,
        });
        fs::remove_dir_all(&home).unwrap();
        let titles: Vec<Option<&str>> = disk.places.iter().map(|place| place.title.as_deref()).collect();
        assert_eq!(titles, [None, Some("เอกสาร"), Some("Music"), Some("Work")]);
        assert_eq!((disk.recent, disk.user.as_str()), (vec![home.join("a & b.txt")], "nobody-has-this-name"));
    }

    #[test]
    fn a_computer_that_says_nothing_is_no_trouble() {
        assert_eq!(Disk::read(&|_| None), Disk::default());
    }

    #[test]
    fn people_have_the_name_that_they_gave() {
        let users = "root:x:0:0:root:/root:/bin/sh\nemma:x:1000:1000:Emma Lind,,,:/home/emma:/bin/bash\nb:x:1:1::/:/";
        assert_eq!(whole_name(users, "emma").as_deref(), Some("Emma Lind"));
        assert_eq!((whole_name(users, "b"), whole_name(users, ""), whole_name("nonsense", "a")), (None, None, None));
    }

    #[test]
    fn addresses_and_lists_can_be_broken() {
        for (address, path) in [
            ("file:///a%20b", Some("/a b")),
            ("file://computer/a", Some("/a")),
            ("file:///a%", Some("/a%")),
            ("file:///a%zz", Some("/a%zz")),
            ("file:///a%00", None),
            ("https://a/b", None),
            ("file://", None),
        ] {
            assert_eq!(path_of(address), path.map(PathBuf::from), "{address}");
        }
        for text in
            ["", "<bookmark", "<bookmark >", "<bookmark href=\"", "<bookmark href=\"file:///a\"", "ก<bookmark ก>"]
        {
            assert!(recently_used(text).is_empty(), "{text}");
        }
        let two = "<bookmark href=\"file:///a\" modified=\"1\"/><bookmark href=\"file:///b\" modified=\"2\"/>";
        assert_eq!(recently_used(two), [PathBuf::from("/b"), PathBuf::from("/a")]);
    }
}
