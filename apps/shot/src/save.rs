//! Where pictures go. None is ever half written, and none takes the place of another file.

use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, process};

use plumora_base::write_whole;
use plumora_files::{numbered, put};
use plumora_look::programs::{named_folder, own_folder, text_of};
use plumora_look::settings::{Kind, SHOT_FOLDER, Settings};
use plumora_look::words::Words;

/// Nobody has a larger `user-dirs.dirs`.
const LARGEST: u64 = 64 << 10;
/// A program has read its picture by then.
const KEPT: Duration = Duration::from_mins(10);

/// The folder that the settings name. The usual one is called as the language says it.
pub fn folder(settings: &Settings, words: &Words, variable: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute())?;
    let named = own_folder(variable, "XDG_CONFIG_HOME", ".config").map(|folder| folder.join("user-dirs.dirs"));
    let named = named.and_then(|file| text_of(&file, LARGEST)).unwrap_or_default();
    let pictures = named_folder(&named, "PICTURES", &home).unwrap_or_else(|| home.join("Pictures"));
    let chosen = settings.get(&SHOT_FOLDER);
    if chosen == SHOT_FOLDER.kind.usual() {
        return Some(pictures.join(words.say("Screenshots")));
    }
    // A path that begins at the root takes the place of all before it.
    Some(chosen.strip_prefix("~/").map_or_else(|| pictures.join(&chosen), |below| home.join(below)))
}

/// Without colons, which some file systems do not have. `time` is like `2026-12-31 14.05.09`.
pub fn name(words: &Words, time: &str) -> String {
    format!("{} {time}.png", words.say("Screenshot"))
}

/// In a folder, which it makes. If there is a file with this name already, it gets a number.
pub fn save(folder: &Path, name: &str, picture: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let new = write_beside(&folder.join(name), picture)?;
    for number in 1..1000 {
        let place = folder.join(numbered(name.as_ref(), number));
        match put(&new, &place) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(given_up(&new, error)),
            Ok(()) => return Ok(place),
        }
    }
    Err(given_up(&new, ErrorKind::AlreadyExists.into()))
}

/// As exactly this file.
pub fn save_as(place: &Path, picture: &[u8]) -> io::Result<PathBuf> {
    let new = write_beside(place, picture)?;
    put(&new, place).map_err(|error| given_up(&new, error))?;
    Ok(place.to_path_buf())
}

/// Takes away what other programs have had long enough. Only for a folder that is ours.
pub fn forget_old(folder: &Path, now: SystemTime) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let changed = file.metadata().and_then(|about| about.modified()).ok();
        if changed.and_then(|changed| now.duration_since(changed).ok()).is_some_and(|age| age > KEPT) {
            // It goes with the session at the latest.
            let _ = fs::remove_file(file.path());
        }
    }
}

fn write_beside(place: &Path, picture: &[u8]) -> io::Result<PathBuf> {
    let mut name = OsString::from(".");
    name.push(place.file_name().ok_or(ErrorKind::InvalidInput)?);
    name.push(format!(".new-{}", process::id()));
    let new = place.with_file_name(name);
    write_whole(&new, picture)?;
    Ok(new)
}

fn given_up(new: &Path, error: io::Error) -> io::Error {
    // There is nothing more to do about it than to say what went wrong.
    let _ = fs::remove_file(new);
    error
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;
    use std::time::SystemTime;

    use plumora_look::settings::Settings;
    use plumora_look::words::{Language, Words};

    use super::{KEPT, folder, forget_old, name, save, save_as};

    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("plumora-shot-{}-{name}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_folder_is_the_one_that_somebody_has() {
        let disk = Disk::new("folder");
        let home = disk.0.clone();
        let variable = |name: &str| (name == "HOME").then(|| OsString::from(&home));
        let of = |settings: &str, language: &str| {
            let words = Words::of(Language::from_locale(language));
            let folder = folder(&Settings::read(settings), &words, &variable).unwrap();
            folder.strip_prefix(&home).map(|it| it.display().to_string()).unwrap_or(folder.display().to_string())
        };
        assert_eq!(of("", "en_US.UTF-8"), "Pictures/Screenshots");
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".config/user-dirs.dirs"), "XDG_PICTURES_DIR=\"$HOME/รูปภาพ\"\n").unwrap();
        assert_eq!(of("", "th_TH.UTF-8"), "รูปภาพ/ภาพหน้าจอ");
        assert_eq!(of("[shot]\nfolder = \"of the screen\"\n", "th_TH.UTF-8"), "รูปภาพ/of the screen");
        assert_eq!(of("[shot]\nfolder = \"~/a/b\"\n", "ar_EG.UTF-8"), "a/b");
        assert_eq!(of("[shot]\nfolder = \"/srv/shots\"\n", "ar_EG.UTF-8"), "/srv/shots");
    }

    #[test]
    fn no_file_takes_the_place_of_another() {
        let disk = Disk::new("save");
        let folder = disk.0.join("new/one");
        let name = name(&Words::of(Language::from_locale("en_US.UTF-8")), "2026-12-31 14.05.09");
        assert_eq!(name, "Screenshot 2026-12-31 14.05.09.png");
        let saved = [b"one", b"two"].map(|picture| save(&folder, &name, picture).unwrap());
        assert_eq!(saved[1], folder.join("Screenshot 2026-12-31 14.05.09 2.png"));
        assert_eq!(saved.map(|file| fs::read(file).unwrap()), [b"one", b"two"]);
        let place = disk.0.join("here.png");
        assert_eq!(save_as(&place, b"three").unwrap(), place);
        assert!(save_as(&place, b"four").is_err());
        assert_eq!(fs::read(&place).unwrap(), b"three");
        // Nothing half finished is left.
        assert_eq!(fs::read_dir(&folder).unwrap().count() + fs::read_dir(&disk.0).unwrap().count(), 4);
    }

    #[test]
    fn what_a_program_has_had_goes() {
        let disk = Disk::new("old");
        let file = save(&disk.0, "picture.png", b"one").unwrap();
        forget_old(&disk.0, SystemTime::now());
        assert!(file.exists());
        forget_old(&disk.0, SystemTime::now() + 2 * KEPT);
        assert!(!file.exists());
    }
}
