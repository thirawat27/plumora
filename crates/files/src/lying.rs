//! What lies in the trash, on all disks.

use std::env::var_os;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use jiff::civil::DateTime;
use plumora_base::unescaped;
use plumora_programs::{own_folder, text_of};

use crate::mounts::mounts;
use crate::trash::{Trashed, info_of, is_own};

/// No note in the trash is longer.
const MOST: u64 = 64 * 1024;

/// Something in a trash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lying {
    /// Where it was is empty when nobody knows that any more.
    pub what: Trashed,
    /// How it was called.
    pub name: OsString,
    /// When somebody has put it there.
    pub time: Option<DateTime>,
}

/// The trash in the home folder, and those on other disks that belong to this person.
pub fn trashes() -> Vec<PathBuf> {
    let home = own_folder(&|name| var_os(name), "XDG_DATA_HOME", ".local/share").map(|data| data.join("Trash"));
    let user = rustix::process::getuid().as_raw();
    let on_disk = |top: PathBuf| [top.join(".Trash").join(user.to_string()), top.join(format!(".Trash-{user}"))];
    let others = mounts().into_iter().flat_map(|mount| on_disk(mount.place)).filter(|trash| is_own(trash, user));
    home.into_iter().chain(others).collect()
}

/// What is in these, the last one first.
pub fn lying(trashes: &[PathBuf]) -> Vec<Lying> {
    let mut all: Vec<Lying> = trashes.iter().flat_map(|trash| in_one(trash)).collect();
    all.sort_by(|one, other| other.time.cmp(&one.time).then_with(|| one.name.cmp(&other.name)));
    all
}

fn in_one(trash: &Path) -> Vec<Lying> {
    let top = top_of(trash);
    let one = |entry: fs::DirEntry| {
        let (file, name) = (entry.path(), entry.file_name());
        let info = info_of(trash, &name);
        let note = text_of(&info, MOST).unwrap_or_default();
        let value = |key: &str| note.lines().find_map(|line| line.strip_prefix(key)).map(str::trim);
        let from = value("Path=").map(|path| PathBuf::from(unescaped(path)));
        let from = from.and_then(|from| sound(from, top.as_deref())).unwrap_or_default();
        let name = from.file_name().map_or(name, Into::into);
        let time = value("DeletionDate=").and_then(|time| time.parse().ok());
        Lying { what: Trashed { from, file, info }, name, time }
    };
    fs::read_dir(trash.join("files")).into_iter().flatten().flatten().map(one).collect()
}

/// The folder of the disk from which the notes of a trash count. Nothing for the one at home.
fn top_of(trash: &Path) -> Option<PathBuf> {
    let (name, above) = (trash.file_name()?.to_str()?, trash.parent()?);
    if name.starts_with(".Trash-") {
        return Some(above.to_path_buf());
    }
    (above.file_name()? == ".Trash").then(|| above.parent().map(Path::to_path_buf))?
}

/// Somebody else can have written what stands on a stick. Nothing of it comes to another place than that stick.
fn sound(from: PathBuf, top: Option<&Path>) -> Option<PathBuf> {
    if from.as_os_str().is_empty() {
        return None;
    }
    let is_plain = from.components().all(|part| matches!(part, Component::Normal(_) | Component::RootDir));
    let from = match top {
        Some(top) => top.join(&from),
        None => from,
    };
    let is_inside = top.is_none_or(|top| from.starts_with(top));
    (is_plain && is_inside && from.is_absolute() && from.file_name().is_some()).then_some(from)
}

impl Trashed {
    /// The same, but it is put back to another place.
    pub fn going_to(self, place: PathBuf) -> Self {
        Self { from: place, ..self }
    }

    /// Where it lies now.
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Its note goes, once the file has gone for good.
    pub fn forget(&self) -> io::Result<()> {
        match fs::remove_file(&self.info) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{lying, sound, top_of};
    use crate::testing::Disk;
    use crate::trash::{restore, trash_by};

    #[test]
    fn what_was_put_there_is_found_and_comes_back() {
        let disk = Disk::new("lying");
        let trash = disk.path("data/Trash");
        fs::create_dir_all(disk.path("in")).unwrap();
        for name in ["in/ก 1.txt", "in/b"] {
            fs::write(disk.path(name), name).unwrap();
            trash_by(&disk.path(name), Some(&trash), 1).unwrap();
        }
        fs::write(trash.join("files/alone"), "nobody knows").unwrap();
        let all = lying(&[trash, disk.path("none")]);
        let names: Vec<_> = all.iter().map(|it| it.name.to_str().unwrap()).collect();
        assert_eq!(names, ["b", "ก 1.txt", "alone"]);
        assert!(all[2].what.from.as_os_str().is_empty() && all[0].time.is_some());
        restore(&all[1].what).unwrap();
        assert_eq!(fs::read_to_string(disk.path("in/ก 1.txt")).unwrap(), "in/ก 1.txt");
        assert!(!all[1].what.info.exists() && all[0].what.forget().is_ok() && all[0].what.forget().is_ok());
    }

    #[test]
    fn a_note_on_a_stick_leads_to_no_other_place() {
        let top = top_of("/media/a/.Trash-1000".as_ref());
        assert_eq!(top, Some(PathBuf::from("/media/a")));
        assert_eq!(top_of("/media/a/.Trash/1000".as_ref()), top);
        assert_eq!(top_of("/home/a/.local/share/Trash".as_ref()), None);
        let of = |path: &str| sound(path.into(), top.as_deref());
        assert_eq!(of("b/c"), Some("/media/a/b/c".into()));
        assert_eq!((of("../b"), of("/home/a/.bashrc"), of("")), (None, None, None));
        assert_eq!(sound("/b".into(), None), Some("/b".into()));
        assert_eq!((sound("b".into(), None), sound("/a/../b".into(), None)), (None, None));
    }
}
