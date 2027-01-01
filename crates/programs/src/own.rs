//! The folders of the person, by their names in the specifications.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::files::text_of;

/// Nobody has a larger `user-dirs.dirs`.
const LARGEST: u64 = 64 << 10;

/// A folder of the person that a variable names, or else this one in the home folder.
pub fn own_folder(variable: &dyn Fn(&str) -> Option<OsString>, name: &str, usual: &str) -> Option<PathBuf> {
    let path = |name| variable(name).map(PathBuf::from).filter(|path| path.is_absolute());
    path(name).or_else(|| Some(path("HOME")?.join(usual)))
}

/// Where a program keeps something that it makes: in the folder of the person for such things, or where somebody wants it.
/// `word` and `usual` are that folder, as in `PICTURES` and `Pictures`. `chosen` is beside them, or a whole path.
pub fn kept_in(
    variable: &dyn Fn(&str) -> Option<OsString>,
    (word, usual): (&str, &str),
    chosen: &str,
) -> Option<PathBuf> {
    let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute())?;
    let named = own_folder(variable, "XDG_CONFIG_HOME", ".config").map(|folder| folder.join("user-dirs.dirs"));
    let named = named.and_then(|file| text_of(&file, LARGEST)).unwrap_or_default();
    let all = named_folder(&named, word, &home).unwrap_or_else(|| home.join(usual));
    // A path that begins at the root takes the place of all before it.
    Some(chosen.strip_prefix("~/").map_or_else(|| all.join(chosen), |below| home.join(below)))
}

/// The folder on the desktop, by `user-dirs.dirs`. Somebody who wants none has the home folder there, and then there is
/// nothing.
pub fn desktop_folder(variable: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute())?;
    let folder = kept_in(variable, ("DESKTOP", "Desktop"), "")?;
    (folder.components().ne(home.components())).then_some(folder)
}

/// The folder for something in the text of `user-dirs.dirs`, from a line such as `XDG_MUSIC_DIR="$HOME/Music"`.
pub fn named_folder(text: &str, word: &str, home: &Path) -> Option<PathBuf> {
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

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{desktop_folder, named_folder, own_folder};

    #[test]
    fn folders_are_where_the_person_wants_them() {
        let text = "# x\nXDG_DESKTOP_DIR=\"$HOME/โต๊ะ\"\nXDG_MUSIC_DIR=\"/music\"\nXDG_VIDEOS_DIR=\"videos\"\n";
        let named = |word: &str| named_folder(text, word, Path::new("/home/a"));
        assert_eq!(named("DESKTOP"), Some(PathBuf::from("/home/a/โต๊ะ")));
        assert_eq!((named("MUSIC"), named("VIDEOS"), named("DESK")), (Some("/music".into()), None, None));
        let variable = |name: &str| match name {
            "HOME" => Some("/home/a".into()),
            "XDG_DATA_HOME" => Some("/data".into()),
            "XDG_STATE_HOME" => Some("state".into()),
            _ => None,
        };
        assert_eq!(own_folder(&variable, "XDG_DATA_HOME", ".local/share"), Some("/data".into()));
        assert_eq!(own_folder(&variable, "XDG_STATE_HOME", ".local/state"), Some("/home/a/.local/state".into()));
        assert_eq!(own_folder(&|_| None, "XDG_DATA_HOME", ".local/share"), None);
    }

    #[test]
    fn the_folder_is_the_one_that_somebody_has_chosen() {
        let disk = std::env::temp_dir().join(format!("plumora-own-{}", std::process::id()));
        let of = |text: Option<&str>| {
            fs::create_dir_all(disk.join(".config")).unwrap();
            let file = disk.join(".config/user-dirs.dirs");
            text.map_or_else(|| _ = fs::remove_file(&file), |text| fs::write(&file, text).unwrap());
            desktop_folder(&|name| (name == "HOME").then(|| OsString::from(&disk)))
        };
        assert_eq!(of(None), Some(disk.join("Desktop")));
        assert_eq!(of(Some("XDG_DESKTOP_DIR=\"$HOME/เดสก์ท็อป\"\n")), Some(disk.join("เดสก์ท็อป")));
        assert_eq!(of(Some("XDG_DESKTOP_DIR=\"$HOME/\"\n")), None);
        assert_eq!(desktop_folder(&|_| None), None);
        fs::remove_dir_all(&disk).unwrap();
    }
}
