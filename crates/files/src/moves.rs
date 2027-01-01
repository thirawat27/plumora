//! Gives files other names and places. Nothing that is there already is ever replaced.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;

/// No file system takes a longer name.
const LONGEST: usize = 255;

/// Fails with [`ErrorKind::AlreadyExists`] if something is there, and then nothing has changed.
pub fn put(from: &Path, to: &Path) -> io::Result<()> {
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Some file systems, mostly those of other computers, cannot promise it.
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => put_slowly(from, to),
        Err(error) => Err(error.into()),
    }
}

fn put_slowly(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    if fs::symlink_metadata(from)?.is_dir() {
        // Even if something comes there right now: a folder can only take the place of an empty folder.
        return fs::rename(from, to);
    }
    // A second name is never given over another file. Then the first one goes.
    match fs::hard_link(from, to) {
        Ok(()) => fs::remove_file(from),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(error),
        Err(_) => put_over_own(from, to),
    }
}

/// Where a file has only one name, such as on many sticks and phones. An empty file keeps the name free from others until
/// the real one takes its place.
fn put_over_own(from: &Path, to: &Path) -> io::Result<()> {
    fs::symlink_metadata(from)?;
    drop(fs::File::create_new(to)?);
    fs::rename(from, to).inspect_err(|_| {
        // Nobody has written into it meanwhile, or it is no longer ours.
        if fs::symlink_metadata(to).is_ok_and(|is| is.is_file() && is.len() == 0) {
            _ = fs::remove_file(to);
        }
    })
}

/// Whether a file can have this name.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= LONGEST && !matches!(name, "." | "..") && !name.contains(['/', '\0'])
}

/// `a.txt` becomes `a 2.txt`, and so on. The first one is the name itself.
pub fn numbered(name: &OsStr, number: u32) -> OsString {
    numbered_to(name, number, LONGEST)
}

/// The same with a name that is not longer than `longest` bytes.
pub(crate) fn numbered_to(name: &OsStr, number: u32, longest: usize) -> OsString {
    if number < 2 && name.len() <= longest {
        return name.to_os_string();
    }
    let (stem, end) = halves(name);
    // There has to be room for the number.
    let most = longest.saturating_sub(end.len() + 12);
    let stem = match stem.to_str() {
        Some(text) => OsStr::new(&text[..text.floor_char_boundary(most)]),
        None => OsStr::from_bytes(&stem.as_bytes()[..stem.len().min(most)]),
    };
    let mut all = stem.to_os_string();
    if number > 1 {
        all.push(format!(" {number}"));
    }
    all.push(end);
    all
}

/// The name and its end, such as `.txt` or `.tar.gz`.
pub fn halves(name: &OsStr) -> (&OsStr, &OsStr) {
    let bytes = name.as_bytes();
    let last = |bytes: &[u8]| bytes.iter().rposition(|byte| *byte == b'.').filter(|at| *at > 0);
    let is_end = |end: &[u8]| (2..=9).contains(&end.len()) && !end.contains(&b' ');
    let Some(at) = last(bytes).filter(|at| is_end(&bytes[*at..])) else { return (name, OsStr::new("")) };
    let at = last(&bytes[..at]).filter(|first| &bytes[*first..at] == b".tar").unwrap_or(at);
    (OsStr::from_bytes(&bytes[..at]), OsStr::from_bytes(&bytes[at..]))
}

/// Makes an empty folder with the first of these names that nothing has, and says which one that was.
pub fn make_folder(inside: &Path, name: &str) -> io::Result<OsString> {
    let mut number = 1;
    loop {
        let name = numbered(OsStr::new(name), number);
        match fs::create_dir(inside.join(&name)) {
            Ok(()) => return Ok(name),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

/// Then it can move there at once. Between disks people expect a copy.
pub fn are_on_one_disk(path: &Path, folder: &Path) -> bool {
    let disk = |is: io::Result<fs::Metadata>| is.ok().map(|is| is.dev());
    let own = disk(fs::symlink_metadata(path));
    own.is_some() && own == disk(fs::metadata(folder))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::io::ErrorKind;
    use std::os::unix::fs::symlink;

    use super::{halves, is_name, make_folder, numbered, put, put_over_own, put_slowly};
    use crate::testing::Disk;

    #[test]
    fn nothing_is_ever_replaced() {
        let disk = Disk::new("moves");
        for put in [put, put_slowly] {
            for (name, text) in [("a", "one"), ("b", "two")] {
                fs::write(disk.path(name), text).unwrap();
            }
            _ = fs::create_dir(disk.path("empty"));
            symlink("nowhere", disk.path("link")).unwrap();
            for to in ["b", "empty", "link", "a"] {
                let error = put(&disk.path("a"), &disk.path(to)).unwrap_err();
                assert_eq!(error.kind(), ErrorKind::AlreadyExists, "{to}");
            }
            assert_eq!(put(&disk.path("empty"), &disk.path("b")).unwrap_err().kind(), ErrorKind::AlreadyExists);
            assert!(put(&disk.path("none"), &disk.path("c")).is_err());
            let texts = ["a", "b"].map(|name| fs::read_to_string(disk.path(name)).unwrap());
            assert_eq!(texts, ["one", "two"]);
            put(&disk.path("a"), &disk.path("c")).unwrap();
            put(&disk.path("link"), &disk.path("other link")).unwrap();
            put(&disk.path("empty"), &disk.path("folder")).unwrap();
            assert_eq!(fs::read_to_string(disk.path("c")).unwrap(), "one");
            assert!(!disk.path("a").exists() && fs::symlink_metadata(disk.path("link")).is_err());
            for name in ["b", "c", "other link"] {
                fs::remove_file(disk.path(name)).unwrap();
            }
            fs::remove_dir(disk.path("folder")).unwrap();
        }
    }

    #[test]
    fn a_file_with_one_name_replaces_nothing_either() {
        let disk = Disk::new("one-name");
        fs::write(disk.path("a"), "one").unwrap();
        fs::write(disk.path("b"), "two").unwrap();
        assert_eq!(put_over_own(&disk.path("a"), &disk.path("b")).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert!(put_over_own(&disk.path("none"), &disk.path("c")).is_err() && !disk.path("c").exists());
        put_over_own(&disk.path("a"), &disk.path("c")).unwrap();
        let texts = ["b", "c"].map(|name| fs::read_to_string(disk.path(name)).unwrap());
        assert_eq!((texts, disk.path("a").exists()), (["two".into(), "one".into()], false));
    }

    #[test]
    fn a_name_is_one_that_a_file_can_have() {
        assert!(["a", "รายงาน", ".a", "a b", "…"].into_iter().all(is_name));
        assert!(["", ".", "..", "a/b", "a\0"].into_iter().all(|name| !is_name(name)));
        assert!(!is_name(&"ก".repeat(86)) && is_name(&"ก".repeat(85)));
    }

    #[test]
    fn the_end_of_a_name_stays_at_the_end() {
        let of = |name| {
            let (stem, end) = halves(OsStr::new(name));
            (stem.to_str().unwrap().to_string(), end.to_str().unwrap().to_string())
        };
        for (name, stem, end) in [
            ("a.txt", "a", ".txt"),
            ("a.tar.gz", "a", ".tar.gz"),
            (".hidden", ".hidden", ""),
            ("v1. The end", "v1. The end", ""),
            ("plain", "plain", ""),
            ("a.", "a.", ""),
            ("รูป.png", "รูป", ".png"),
        ] {
            assert_eq!(of(name), (stem.to_string(), end.to_string()), "{name}");
        }
        assert_eq!(numbered(OsStr::new("a.txt"), 1), "a.txt");
        assert_eq!(numbered(OsStr::new("a.tar.gz"), 3), "a 3.tar.gz");
        let long = numbered(OsStr::new(&("ก".repeat(83) + ".txt")), 2);
        assert!(long.len() <= 255 && long.to_str().unwrap().ends_with("ก 2.txt"));
    }

    #[test]
    fn a_new_folder_takes_a_free_name() {
        let disk = Disk::new("folders");
        fs::write(disk.path("New folder 2"), "a file").unwrap();
        let names = [0; 3].map(|_| make_folder(&disk.0, "New folder").unwrap());
        assert_eq!(names, ["New folder", "New folder 3", "New folder 4"]);
    }
}
