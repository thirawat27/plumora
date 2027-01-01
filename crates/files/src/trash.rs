//! The trash that all desktops share, by the rules of freedesktop.org. A file goes there on its own disk, so that nothing
//! is ever copied, and nothing is lost when that goes wrong halfway.

use std::env::var_os;
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use plumora_base::escaped;
use plumora_programs::own_folder;
use plumora_words as words;

use crate::moves::{numbered_to, put};

/// More files of the same name are not looked for.
const MOST: u32 = 100_000;
const NOTE: &str = ".trashinfo";
/// No file system takes a longer name.
const LONGEST: usize = 255 - NOTE.len();

/// Something in the trash, and where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trashed {
    pub from: PathBuf,
    pub(crate) file: PathBuf,
    /// Says to every program where it was.
    pub(crate) info: PathBuf,
}

/// Puts it into the trash.
pub fn trash(path: &Path) -> io::Result<Trashed> {
    let home = own_folder(&|name| var_os(name), "XDG_DATA_HOME", ".local/share").map(|data| data.join("Trash"));
    trash_by(path, home.as_deref(), rustix::process::getuid().as_raw())
}

/// Puts it back. If something else is there now, it stays in the trash.
pub fn restore(what: &Trashed) -> io::Result<()> {
    put(&what.file, &what.from)?;
    // Without its file nobody misses it, and other programs take it away as well.
    _ = fs::remove_file(&what.info);
    Ok(())
}

pub(crate) fn trash_by(path: &Path, home: Option<&Path>, user: u32) -> io::Result<Trashed> {
    let disk = fs::symlink_metadata(path)?.dev();
    if let Some(home) = home.filter(|home| disk_of(home) == Some(disk)) {
        make(home)?;
        return into(home, path, path);
    }
    let top = path.ancestors().skip(1).take_while(|it| disk_of(it) == Some(disk)).last();
    let top = top.ok_or(ErrorKind::CrossesDevices)?;
    let trash = of_disk(top, user)?;
    into(&trash, path, path.strip_prefix(top).unwrap_or(path))
}

/// Of the folder itself, or else of the one in which it would be.
fn disk_of(path: &Path) -> Option<u64> {
    path.ancestors().find_map(|it| fs::metadata(it).ok()).map(|it| it.dev())
}

/// The trash of a person on another disk, such as a stick.
fn of_disk(top: &Path, user: u32) -> io::Result<PathBuf> {
    const STICKY: u32 = 0o1000;
    let shared = top.join(".Trash");
    // Whoever has made that folder must not be able to look into the trash of others.
    let is_sound = fs::symlink_metadata(&shared).is_ok_and(|it| it.is_dir() && it.mode() & STICKY != 0);
    if is_sound {
        let own = shared.join(user.to_string());
        if make(&own).is_ok() && is_own(&own, user) {
            return Ok(own);
        }
    }
    let own = top.join(format!(".Trash-{user}"));
    make(&own)?;
    if is_own(&own, user) { Ok(own) } else { Err(ErrorKind::PermissionDenied.into()) }
}

pub(crate) fn is_own(folder: &Path, user: u32) -> bool {
    fs::symlink_metadata(folder).is_ok_and(|it| it.is_dir() && it.uid() == user)
}

fn make(trash: &Path) -> io::Result<()> {
    let mut maker = DirBuilder::new();
    maker.recursive(true).mode(0o700);
    ["files", "info"].iter().try_for_each(|name| maker.create(trash.join(name)))
}

/// `known` is where it was, for the others.
fn into(trash: &Path, path: &Path, known: &Path) -> io::Result<Trashed> {
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    let time = words::now().strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let text = format!("[Trash Info]\nPath={}\nDeletionDate={time}\n", escaped(known.as_os_str()));
    for number in 1..MOST {
        // Its note has a longer name than the file itself.
        let name = numbered_to(name, number, LONGEST);
        let (file, info) = (trash.join("files").join(&name), info_of(trash, &name));
        // Whoever has made this file has the name for himself.
        let mut made = match File::create_new(&info) {
            Ok(made) => made,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        let done = made.write_all(text.as_bytes()).and_then(|()| made.sync_all()).and_then(|()| put(path, &file));
        match done {
            Ok(()) => return Ok(Trashed { from: path.to_path_buf(), file, info }),
            Err(error) => {
                _ = fs::remove_file(&info);
                if error.kind() != ErrorKind::AlreadyExists {
                    return Err(error);
                }
            }
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

pub(crate) fn info_of(trash: &Path, name: &OsStr) -> PathBuf {
    let mut name = name.to_os_string();
    name.push(NOTE);
    trash.join("info").join(name)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::ErrorKind;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    use std::path::Path;

    use super::{of_disk, restore, trash_by};
    use crate::testing::Disk;

    #[test]
    fn a_file_goes_into_the_trash_and_comes_back() {
        let disk = Disk::new("trash");
        let (home, path) = (disk.path("data/Trash"), disk.path("50% ก.txt"));
        fs::write(&path, "one").unwrap();
        let first = trash_by(&path, Some(&home), 1).unwrap();
        fs::write(&path, "two").unwrap();
        let second = trash_by(&path, Some(&home), 1).unwrap();
        assert!(!path.exists());
        let texts = ["50% ก.txt", "50% ก 2.txt"].map(|name| fs::read_to_string(home.join("files").join(name)).unwrap());
        assert_eq!(texts, ["one", "two"]);
        let info = fs::read_to_string(home.join("info/50% ก 2.txt.trashinfo")).unwrap();
        let lines: Vec<&str> = info.lines().collect();
        assert_eq!(lines[0], "[Trash Info]");
        assert!(lines[1].starts_with("Path=/") && lines[1].ends_with("/50%25%20%E0%B8%81.txt"), "{info}");
        assert!(lines[2].starts_with("DeletionDate=20") && lines[2].len() == "DeletionDate=2026-12-31T10:00:00".len());
        assert_eq!(fs::metadata(&home).unwrap().mode() & 0o777, 0o700);

        restore(&first).unwrap();
        // Another one is there now, and stays.
        assert_eq!(restore(&second).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "one");
        assert_eq!(fs::read_to_string(home.join("files/50% ก 2.txt")).unwrap(), "two");
        assert!(home.join("info/50% ก 2.txt.trashinfo").exists() && !home.join("info/50% ก.txt.trashinfo").exists());
    }

    #[test]
    fn a_file_without_a_note_in_the_trash_is_not_replaced() {
        let disk = Disk::new("lonely");
        let home = disk.path("Trash");
        fs::create_dir_all(home.join("files")).unwrap();
        fs::write(home.join("files/a"), "old").unwrap();
        fs::write(disk.path("a"), "new").unwrap();
        trash_by(&disk.path("a"), Some(&home), 1).unwrap();
        assert_eq!(fs::read_to_string(home.join("files/a")).unwrap(), "old");
        assert_eq!(fs::read_to_string(home.join("files/a 2")).unwrap(), "new");
        assert!(!home.join("info/a.trashinfo").exists());
    }

    #[test]
    fn the_longest_names_go_too() {
        let disk = Disk::new("long");
        let home = disk.path("Trash");
        for (at, name) in ["ก".repeat(85), "a".repeat(251) + ".txt"].into_iter().enumerate() {
            for text in ["one", "two"] {
                fs::write(disk.path(&name), text).unwrap();
                let gone = trash_by(&disk.path(&name), Some(&home), 1).unwrap();
                assert!(text == "one" || at == 0 || gone.file.to_str().unwrap().ends_with("a 2.txt"));
                if text == "two" {
                    restore(&gone).unwrap();
                    assert_eq!(fs::read_to_string(disk.path(&name)).unwrap(), "two");
                }
            }
        }
    }

    #[test]
    fn folders_and_links_go_as_they_are() {
        let disk = Disk::new("kinds");
        let home = disk.path("Trash");
        fs::create_dir(disk.path("folder")).unwrap();
        fs::write(disk.path("folder/a"), "in it").unwrap();
        symlink(disk.path("folder"), disk.path("link")).unwrap();
        for name in ["link", "folder"] {
            trash_by(&disk.path(name), Some(&home), 1).unwrap();
        }
        assert_eq!(fs::read_to_string(home.join("files/folder/a")).unwrap(), "in it");
        assert!(fs::symlink_metadata(home.join("files/link")).unwrap().is_symlink());
        assert!(trash_by(&disk.path("none"), Some(&home), 1).is_err());
    }

    #[test]
    fn a_disk_has_a_trash_of_its_own() {
        let disk = Disk::new("disk");
        let user = fs::metadata(&disk.0).unwrap().uid();
        let own = disk.path(&format!(".Trash-{user}"));
        assert_eq!(of_disk(&disk.0, user).unwrap(), own);
        // Everybody could write into this one, or it leads somewhere else.
        fs::create_dir(disk.path(".Trash")).unwrap();
        assert_eq!(of_disk(&disk.0, user).unwrap(), own);
        fs::set_permissions(disk.path(".Trash"), fs::Permissions::from_mode(0o1777)).unwrap();
        assert_eq!(of_disk(&disk.0, user).unwrap(), disk.path(&format!(".Trash/{user}")));
        fs::rename(disk.path(".Trash"), disk.path("real")).unwrap();
        symlink(disk.path("real"), disk.path(".Trash")).unwrap();
        assert_eq!(of_disk(&disk.0, user).unwrap(), own);
        assert_eq!(of_disk(&disk.0, user + 1).unwrap_err().kind(), ErrorKind::PermissionDenied);
    }

    #[test]
    fn the_note_on_another_disk_begins_at_its_top() {
        let shared = Path::new("/dev/shm");
        let disk = Disk::new("other");
        let is_other = fs::metadata(shared).is_ok_and(|it| it.dev() != fs::metadata(&disk.0).unwrap().dev());
        let path = shared.join(format!("plumora-trash-{}", std::process::id()));
        // Not every computer has two disks for this.
        if !is_other || fs::write(&path, "far").is_err() {
            return;
        }
        let user = rustix::process::getuid().as_raw();
        let made = trash_by(&path, Some(&disk.path("Trash")), user).unwrap();
        let info = fs::read_to_string(&made.info).unwrap();
        assert!(info.contains(&format!("\nPath=plumora-trash-{}\n", std::process::id())), "{info}");
        restore(&made).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "far");
        fs::remove_file(&path).unwrap();
        // Only empty folders go, and only if nobody else had a trash there.
        for folder in ["files", "info", ""] {
            _ = fs::remove_dir(shared.join(format!(".Trash-{user}")).join(folder));
        }
    }
}
