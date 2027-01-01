//! The folders of the person that are always there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use plumora_look::files::FOLDERS;
use plumora_look::programs::{named_folder, own_folder, text_of};
use plumora_look::words::{Words, to_say};
use plumora_look::{Picture, picture};

const HOME: Picture = picture!("icons", "home");

/// A folder that is always there.
pub struct Shortcut {
    pub place: PathBuf,
    /// In English, or nothing if its own name counts.
    name: Option<&'static str>,
    pub picture: Picture,
}

/// The home folder and those that `user-dirs.dirs` names in it.
pub fn shortcuts(variable: &dyn Fn(&str) -> Option<OsString>) -> Vec<Shortcut> {
    let Some(home) = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute()) else { return Vec::new() };
    let named = own_folder(variable, "XDG_CONFIG_HOME", ".config").map(|it| it.join("user-dirs.dirs"));
    let named = named.and_then(|file| text_of(&file, 1 << 16)).unwrap_or_default();
    let mut all = vec![Shortcut { place: home.clone(), name: Some(to_say("Home")), picture: HOME }];
    for (word, usual, picture) in FOLDERS {
        // Nobody looks for these two every day.
        if matches!(word, "PUBLICSHARE" | "TEMPLATES") {
            continue;
        }
        let place = named_folder(&named, word, &home).unwrap_or_else(|| home.join(usual));
        // One that nobody wants is the home folder itself.
        if place != home && !all.iter().any(|it| it.place == place) {
            // In another language the folder has its name from there.
            let is_usual = place.file_name().is_some_and(|name| name == usual);
            all.push(Shortcut { place, name: is_usual.then_some(usual), picture });
        }
    }
    all
}

impl Shortcut {
    pub fn title(&self, words: &Words) -> String {
        match self.name {
            Some(name) => words.say(name).to_string(),
            None => plumora_files::title(self.place.file_name().unwrap_or_default()),
        }
    }
}

/// The drawing of a folder that has its own.
pub fn shortcut_picture(all: &[Shortcut], path: &Path) -> Option<Picture> {
    // The home folder looks like the others when it lies among them.
    all.iter().skip(1).find(|it| it.place == path).map(|it| it.picture)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use plumora_look::words::{Language, Words};

    use super::shortcuts;
    use crate::testing::Disk;

    #[test]
    fn folders_are_where_the_person_has_them() {
        let disk = Disk::new("side");
        fs::create_dir(disk.path(".config")).unwrap();
        let text = "XDG_MUSIC_DIR=\"$HOME/เพลง\"\nXDG_VIDEOS_DIR=\"$HOME/\"\n";
        fs::write(disk.path(".config/user-dirs.dirs"), text).unwrap();
        let all = shortcuts(&|name| (name == "HOME").then(|| disk.0.clone().into()));
        let words = Words::of(Language::from_locale("C"));
        let names: Vec<_> = all.iter().map(|it| it.title(&words)).collect();
        assert_eq!(names, ["Home", "Desktop", "Documents", "Downloads", "Pictures", "เพลง"]);
        assert!(shortcuts(&|_| None).is_empty());
    }
}
