//! The folders of the person, as all programs know them.

use std::path::{Path, PathBuf};

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Something in the home folder.
pub fn in_home(path: &str) -> Option<PathBuf> {
    Some(home()?.join(path))
}

/// In which programs keep what the person has chosen.
pub fn config() -> Option<PathBuf> {
    own("XDG_CONFIG_HOME", ".config")
}

/// What the person has made with them.
pub fn data() -> Option<PathBuf> {
    own("XDG_DATA_HOME", ".local/share")
}

/// What they remember, and nobody would miss on another computer.
pub fn state() -> Option<PathBuf> {
    own("XDG_STATE_HOME", ".local/state")
}

/// What can be made again.
pub fn cache() -> Option<PathBuf> {
    own("XDG_CACHE_HOME", ".cache")
}

/// The one that the person has chosen, or the usual one. What is no whole path does not count, and would be another
/// folder for every program.
fn own(name: &str, usual: &str) -> Option<PathBuf> {
    let own = std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.is_absolute());
    own.or_else(|| in_home(usual))
}

/// The file `user-dirs.dirs`, which says where the folders for pictures, music and so on are.
pub fn names() -> String {
    let file = config().map(|settings| settings.join("user-dirs.dirs"));
    file.and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default()
}

/// What that file says in lines such as `XDG_MUSIC_DIR="$HOME/Music"` about the folder `MUSIC`. If it
/// says nothing there is no answer, and if it says the home folder itself the person wants none.
pub fn named(text: &str, name: &str, home: &Path) -> Option<Option<PathBuf>> {
    let start = format!("XDG_{name}_DIR=");
    let line = text.lines().find_map(|line| line.trim().strip_prefix(start.as_str()))?;
    let value = line.trim().trim_matches('"').replace("\\\"", "\"");
    let folder = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_matches('/')),
        None => PathBuf::from(value),
    };
    // With and without a `/` at the end it is the same.
    Some((folder.is_absolute() && folder.components().ne(home.components())).then_some(folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_where_the_person_has_put_it() {
        let text = "# text\nXDG_MUSIC_DIR=\"$HOME/\"\n XDG_VIDEOS_DIR=\"/data/Films\"\nXDG_DESKTOP_DIR=\"$HOME/a b/\"\n";
        let named = |name: &str| named(text, name, Path::new("/home/a"));
        assert_eq!([named("PICTURES"), named("MUSIC")], [None, Some(None)]);
        assert_eq!(named("VIDEOS"), Some(Some("/data/Films".into())));
        assert_eq!(named("DESKTOP"), Some(Some("/home/a/a b".into())));
    }
}
