//! What nobody has needed for a long time: in the trash, among the downloads, and what programs only keep to be faster.
//! Downloads go into the trash first, always.

use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use plumora_programs::{named_folder, own_folder, text_of};

use crate::size::size_of;
use crate::trash::{info_of, trash_by};

/// No list of folders and no note in the trash is longer.
const MOST: u64 = 64 * 1024;
const DAY: i64 = 24 * 60 * 60;

/// After how many days something is old. 0 is never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub trash: u32,
    pub downloads: u32,
    pub kept: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It is in the trash, and goes for good.
    Trash,
    /// It goes into the trash.
    Download,
    /// A program has kept it to be faster, and makes it again when it needs it.
    Kept,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Old {
    pub kind: Kind,
    pub path: PathBuf,
    pub size: u64,
}

/// The folders of a person.
#[derive(Clone, Debug, Default)]
pub struct Places {
    trash: Option<PathBuf>,
    downloads: Option<PathBuf>,
    kept: Option<PathBuf>,
}

impl Places {
    pub fn own() -> Self {
        let variable = |name: &str| std::env::var_os(name);
        let own = |name, usual| own_folder(&variable, name, usual);
        let Some(home) = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute()) else {
            return Self::default();
        };
        let named = own("XDG_CONFIG_HOME", ".config").and_then(|folder| text_of(&folder.join("user-dirs.dirs"), MOST));
        let downloads = named_folder(&named.unwrap_or_default(), "DOWNLOAD", &home);
        // Whoever has no such folder has the home folder in its place, and nothing in there is old.
        let inside = |folder: PathBuf| Some(folder).filter(|folder| !is_around(folder, &home));
        Self {
            trash: own("XDG_DATA_HOME", ".local/share").map(|data| data.join("Trash")),
            downloads: inside(downloads.unwrap_or_else(|| home.join("Downloads"))),
            kept: own("XDG_CACHE_HOME", ".cache").and_then(inside),
        }
    }
}

/// Whether the home folder is this one, or in it. What a link names counts.
fn is_around(folder: &Path, home: &Path) -> bool {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    home.starts_with(folder) || real(home).starts_with(real(folder))
}

/// What is old now, the largest first. It can take a while.
pub fn old(rules: Rules, places: &Places) -> Vec<Old> {
    old_at(rules, places, SystemTime::now())
}

fn old_at(rules: Rules, places: &Places, now: SystemTime) -> Vec<Old> {
    let now = now.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs().cast_signed();
    let limit = |days: u32| (days > 0).then(|| now - i64::from(days) * DAY);
    let mut found = Vec::new();
    if let (Some(limit), Some(trash)) = (limit(rules.trash), &places.trash) {
        in_trash(trash, limit, &mut found);
    }
    if let (Some(limit), Some(downloads)) = (limit(rules.downloads), &places.downloads) {
        for path in inside(downloads).filter(|path| is_old(path, limit)) {
            found.push(Old { kind: Kind::Download, size: size_of(&path), path });
        }
    }
    if let (Some(limit), Some(kept)) = (limit(rules.kept), &places.kept) {
        old_files(kept, limit, &mut found);
    }
    found.sort_by(|one, other| other.size.cmp(&one.size).then_with(|| one.path.cmp(&other.path)));
    found
}

/// Takes them away, and says which of them stay because that did not work.
pub fn clean(all: &[Old], places: &Places) -> Vec<(PathBuf, io::Error)> {
    let mut failed = Vec::new();
    for one in all {
        if let Err(error) = take(one, places)
            && error.kind() != io::ErrorKind::NotFound
        {
            failed.push((one.path.clone(), error));
        }
    }
    failed
}

fn take(one: &Old, places: &Places) -> io::Result<()> {
    match one.kind {
        Kind::Trash => {
            if fs::symlink_metadata(&one.path)?.is_dir() {
                fs::remove_dir_all(&one.path)?;
            } else {
                fs::remove_file(&one.path)?;
            }
            // Its note goes last, so that a file that could not go still says where it was.
            let trash = one.path.parent().and_then(Path::parent).ok_or(io::ErrorKind::InvalidInput)?;
            fs::remove_file(info_of(trash, one.path.file_name().unwrap_or_default()))
        }
        Kind::Download => trash_by(&one.path, places.trash.as_deref(), rustix::process::getuid().as_raw()).map(|_| ()),
        Kind::Kept => {
            fs::remove_file(&one.path)?;
            // The folder that is empty now goes too, as long as it is not that of all programs.
            let within = |folder: &&Path| places.kept.as_deref().is_some_and(|kept| folder.starts_with(kept));
            let own = |folder: &&Path| within(folder) && Some(*folder) != places.kept.as_deref();
            for folder in one.path.ancestors().skip(1).take_while(own) {
                if fs::remove_dir(folder).is_err() {
                    break;
                }
            }
            Ok(())
        }
    }
}

fn in_trash(trash: &Path, limit: i64, found: &mut Vec<Old>) {
    for path in inside(&trash.join("files")) {
        // Without a note nobody knows how long it is there.
        let since = path.file_name().and_then(|name| trashed_at(trash, name));
        if since.is_some_and(|since| since < limit) {
            found.push(Old { kind: Kind::Trash, size: size_of(&path), path });
        }
    }
}

fn trashed_at(trash: &Path, name: &OsStr) -> Option<i64> {
    let note = text_of(&info_of(trash, name), MOST)?;
    let date = note.lines().find_map(|line| line.strip_prefix("DeletionDate="))?;
    let date: DateTime = date.trim().parse().ok()?;
    Some(date.to_zoned_datetime(TimeZone::system()).ok()?.timestamp().as_second())
}

fn inside(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

/// When somebody has last read it, written it or put it there.
fn last(is: &Metadata) -> i64 {
    is.atime().max(is.mtime()).max(is.ctime())
}

/// A folder is as young as the youngest in it. Looking into one makes it young as well, so only its files say so.
fn is_old(path: &Path, limit: i64) -> bool {
    let Ok(is) = fs::symlink_metadata(path) else { return false };
    if !is.is_dir() {
        return last(&is) < limit;
    }
    is.mtime().max(is.ctime()) < limit && fs::read_dir(path).is_ok() && inside(path).all(|path| is_old(&path, limit))
}

fn old_files(kept: &Path, limit: i64, found: &mut Vec<Old>) {
    let Ok(of) = fs::metadata(kept) else { return };
    let mut waiting = vec![kept.to_path_buf()];
    while let Some(folder) = waiting.pop() {
        for path in inside(&folder) {
            // A link is no folder here, wherever it leads, and another disk is not ours.
            let Ok(is) = fs::symlink_metadata(&path) else { continue };
            if is.is_dir() && is.dev() == of.dev() {
                waiting.push(path);
            } else if is.is_file() && last(&is) < limit {
                found.push(Old { kind: Kind::Kept, size: size_of(&path), path });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::time::{Duration, SystemTime};

    use super::{Kind, Places, Rules, clean, is_around, old_at};
    use crate::testing::Disk;

    /// Nobody can say when a file has come, so the clock goes on instead.
    fn after(days: u64) -> SystemTime {
        SystemTime::now() + Duration::from_secs(days * 24 * 60 * 60)
    }

    fn places(disk: &Disk) -> Places {
        let folder = |name| {
            fs::create_dir_all(disk.path(name)).unwrap();
            Some(disk.path(name))
        };
        Places { trash: folder("Trash"), downloads: folder("Downloads"), kept: folder("cache") }
    }

    #[test]
    fn nothing_is_old_unless_somebody_says_so() {
        let disk = Disk::new("never");
        let places = places(&disk);
        fs::write(disk.path("Downloads/a"), "a").unwrap();
        fs::write(disk.path("cache/a"), "a").unwrap();
        assert_eq!(old_at(Rules::default(), &places, after(9000)), []);
        let rules = Rules { trash: 30, downloads: 30, kept: 30 };
        assert_eq!(old_at(rules, &places, after(29)), []);
        assert_eq!(old_at(rules, &places, after(31)).len(), 2);
    }

    #[test]
    fn downloads_go_into_the_trash_first() {
        let disk = Disk::new("downloads");
        let places = places(&disk);
        fs::create_dir(disk.path("Downloads/folder")).unwrap();
        fs::write(disk.path("Downloads/folder/a"), "in it").unwrap();
        let rules = Rules { trash: 1, downloads: 30, kept: 0 };
        let found = old_at(rules, &places, after(31));
        assert_eq!(found.iter().map(|one| one.kind).collect::<Vec<_>>(), [Kind::Download]);
        assert!(clean(&found, &places).is_empty());
        assert_eq!(fs::read_to_string(disk.path("Trash/files/folder/a")).unwrap(), "in it");
        // From now on it is in there for its own time.
        assert_eq!(old_at(rules, &places, after(0)), []);
        let found = old_at(rules, &places, after(2));
        assert_eq!(found.iter().map(|one| one.kind).collect::<Vec<_>>(), [Kind::Trash]);
        assert!(clean(&found, &places).is_empty());
        assert!(!disk.path("Trash/files/folder").exists() && !disk.path("Trash/info/folder.trashinfo").exists());
        assert!(disk.path("Downloads").exists());
    }

    #[test]
    fn what_has_no_note_stays_in_the_trash() {
        let disk = Disk::new("notes");
        let places = places(&disk);
        fs::create_dir_all(disk.path("Trash/files")).unwrap();
        fs::write(disk.path("Trash/files/a"), "a").unwrap();
        assert_eq!(old_at(Rules { trash: 1, ..Rules::default() }, &places, after(400)), []);
    }

    #[test]
    fn links_lead_nowhere() {
        let disk = Disk::new("links");
        let places = places(&disk);
        fs::create_dir_all(disk.path("cache/one/two")).unwrap();
        fs::create_dir(disk.path("mine")).unwrap();
        fs::write(disk.path("mine/a"), "mine").unwrap();
        fs::write(disk.path("cache/one/two/b"), "b").unwrap();
        fs::write(disk.path("cache/c"), "c").unwrap();
        symlink(disk.path("mine"), disk.path("cache/link")).unwrap();
        let found = old_at(Rules { kept: 30, ..Rules::default() }, &places, after(31));
        assert_eq!(found.len(), 2);
        assert!(clean(&found, &places).is_empty());
        assert_eq!(fs::read_to_string(disk.path("mine/a")).unwrap(), "mine");
        // What is empty now goes, but never the folder of all programs.
        assert!(!disk.path("cache/one").exists() && disk.path("cache/link").exists());
        fs::remove_file(disk.path("cache/link")).unwrap();
        assert!(clean(&found, &places).is_empty() && disk.path("cache").exists());
    }

    #[test]
    fn the_home_folder_is_never_one_of_them() {
        let disk = Disk::new("home");
        fs::create_dir(disk.path("home")).unwrap();
        symlink(disk.path("home"), disk.path("link")).unwrap();
        assert!(
            [disk.0.clone(), disk.path("home"), disk.path("link")].iter().all(|it| is_around(it, &disk.path("home")))
        );
        assert!(!is_around(&disk.path("home/Downloads"), &disk.path("home")));
    }
}
