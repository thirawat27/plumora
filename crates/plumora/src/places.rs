//! The folders that everybody looks for: those of the person, and the bookmarks of the file manager.

use crate::desk::path_of;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// Empty for the home folder, which is called differently in every language.
    pub name: String,
    /// A path, or the address of a folder on another computer.
    pub address: String,
    /// The name of its picture.
    pub drawing: &'static str,
}

/// The names in `user-dirs.dirs`, and their pictures.
const FOLDERS: [(&str, &str); 7] = [
    ("DESKTOP", "folder-desktop"),
    ("DOCUMENTS", "folder-documents"),
    ("DOWNLOAD", "folder-download"),
    ("PICTURES", "folder-pictures"),
    ("MUSIC", "folder-music"),
    ("VIDEOS", "folder-videos"),
    ("PUBLICSHARE", "folder-public"),
];

/// More bookmarks than this are in the file manager.
const MOST: usize = 60;

/// Those that are there. A folder on a server that does not answer lets this wait.
pub fn read() -> Vec<Place> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let settings = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    let text = |file: &str| std::fs::read_to_string(settings.join(file)).unwrap_or_default();
    let (folders, bookmarks) = (text("user-dirs.dirs"), text("gtk-3.0/bookmarks"));
    let mut places = places_in(&folders, &bookmarks, &home);
    places.retain(|place| !place.address.starts_with('/') || Path::new(&place.address).is_dir());
    places
}

fn places_in(folders: &str, bookmarks: &str, home: &Path) -> Vec<Place> {
    let address = |path: &Path| path.to_str().map(str::to_string);
    let mut places: Vec<Place> = address(home)
        .map(|address| Place { name: String::new(), address, drawing: "home" })
        .into_iter()
        .collect();
    let mut add = |place: Place| {
        let is_new = places.iter().all(|known| known.address != place.address);
        if is_new && places.len() < MOST {
            places.push(place);
        }
    };
    for (key, drawing) in FOLDERS {
        let Some(path) = folder(folders, key, home) else { continue };
        if let Some((name, address)) = path.file_name().and_then(|name| name.to_str()).zip(address(&path)) {
            add(Place { name: name.to_string(), address, drawing });
        }
    }
    for line in bookmarks.lines() {
        let (uri, name) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let path = path_of(uri);
        let is_remote = path.is_none();
        // Only what is an address, and not a word that a program would take for one of its options.
        let is_address = uri.split_once("://").is_some_and(|(kind, rest)| {
            !rest.is_empty() && !kind.is_empty() && kind.chars().all(|c| c.is_ascii_alphanumeric())
        });
        let address = path.as_deref().map_or_else(|| Some(uri.to_string()), address);
        let Some(address) = address.filter(|_| is_address) else { continue };
        let last = address.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        let name = if name.trim().is_empty() { last } else { name.trim() };
        let drawing = if is_remote { "folder-network" } else { "folder" };
        add(Place { name: name.to_string(), address: address.clone(), drawing });
    }
    places
}

/// From lines such as `XDG_MUSIC_DIR="$HOME/Music"`. One that is the home folder is not wanted.
fn folder(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let start = format!("XDG_{key}_DIR=");
    let line = text.lines().find_map(|line| line.trim().strip_prefix(start.as_str()))?;
    let value = line.trim().trim_matches('"').replace("\\\"", "\"");
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_matches('/')),
        None => PathBuf::from(value),
    };
    (path.is_absolute() && path.components().ne(home.components())).then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_come_from_the_person_and_the_file_manager() {
        let folders = "# text\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_MUSIC_DIR=\"$HOME/\"\nXDG_VIDEOS_DIR=\"/data/Films\"\n";
        let bookmarks = "file:///home/a/Dokumente Mine\nfile:///home/a/My%20Work\nsftp://me@server/srv/www The server\nsmb://box/\n\nnonsense\n--help x\n://x\n";
        let places = places_in(folders, bookmarks, Path::new("/home/a"));
        let seen: Vec<_> =
            places.iter().map(|place| (place.name.as_str(), place.address.as_str(), place.drawing)).collect();
        assert_eq!(
            seen,
            [
                ("", "/home/a", "home"),
                ("Dokumente", "/home/a/Dokumente", "folder-documents"),
                ("Films", "/data/Films", "folder-videos"),
                ("My Work", "/home/a/My Work", "folder"),
                ("The server", "sftp://me@server/srv/www", "folder-network"),
                ("box", "smb://box/", "folder-network"),
            ]
        );
        assert_eq!(places_in("", "", Path::new("/home/a")).len(), 1);
        let many: String = (0..500).map(|index| format!("file:///{index}\n")).collect();
        assert_eq!(places_in("", &many, Path::new("/home/a")).len(), MOST);
    }
}
