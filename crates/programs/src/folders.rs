//! Where programs and icons are.

use std::env::{split_paths, var_os};
use std::path::{Path, PathBuf};

/// The folders with data of programs, the most important first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    data: Vec<PathBuf>,
    home: Option<PathBuf>,
    /// With what somebody has chosen, the most important first.
    choices: Vec<PathBuf>,
}

impl Folders {
    /// `data` are folders such as `/usr/share`, the most important first. `home` can have icons in `.icons`.
    pub fn new(data: Vec<PathBuf>, home: Option<PathBuf>) -> Self {
        let mut folders = Self { data: Vec::new(), home, choices: Vec::new() };
        for folder in data {
            // The specification says that others do not count.
            if folder.is_absolute() && !folders.data.contains(&folder) {
                folders.data.push(folder);
            }
        }
        folders
    }

    /// Those of whoever is logged in.
    pub fn of_session() -> Self {
        Self::from(&|name| var_os(name).map(PathBuf::from).filter(|it| !it.as_os_str().is_empty()))
    }

    fn from(variable: &dyn Fn(&str) -> Option<PathBuf>) -> Self {
        let home = variable("HOME").filter(|it| it.is_absolute());
        let chosen = variable("XDG_CONFIG_HOME").filter(|it| it.is_absolute());
        let chosen = chosen.or_else(|| home.as_ref().map(|it| it.join(".config")));
        let all = variable("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".into());
        let choices = chosen.into_iter().chain(split_paths(&all)).filter(|it| it.is_absolute()).collect();
        let own = variable("XDG_DATA_HOME").filter(|it| it.is_absolute());
        let own = own.or_else(|| home.as_ref().map(|it| it.join(".local/share")));
        let system = variable("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut data: Vec<PathBuf> = own.iter().cloned().collect();
        data.extend(split_paths(&system));
        // Most distributions name these in XDG_DATA_DIRS. Where not, the system has the last word.
        data.extend(own.map(|it| it.join("flatpak/exports/share")));
        data.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"].map(PathBuf::from));
        Self { choices, ..Self::new(data, home) }
    }

    pub(crate) fn applications(&self) -> impl Iterator<Item = PathBuf> {
        self.data.iter().map(|it| it.join("applications"))
    }

    /// Where something about the kinds of files can be.
    pub(crate) fn kinds(&self, name: &str) -> Vec<PathBuf> {
        self.data.iter().map(|it| it.join("mime").join(name)).collect()
    }

    /// Where a file with choices can be. One for this desktop alone comes before that for all.
    pub(crate) fn defaults(&self, name: &str) -> Vec<PathBuf> {
        let folders = self.choices.iter().cloned().chain(self.applications());
        folders.flat_map(|folder| [folder.join(format!("plumora-{name}")), folder.join(name)]).collect()
    }

    /// Folders with files that somebody has chosen or that a distribution has chosen for them, the own one first.
    pub(crate) fn all_choices(&self) -> &[PathBuf] {
        &self.choices
    }

    #[cfg(test)]
    pub(crate) fn with_choices(choices: Vec<PathBuf>) -> Self {
        Self { choices, ..Self::new(Vec::new(), None) }
    }

    /// Where this person's own choices are.
    pub(crate) fn own_choices(&self) -> Option<&Path> {
        self.choices.first().map(PathBuf::as_path)
    }

    /// The folders with themes of icons.
    pub(crate) fn icons(&self) -> Vec<PathBuf> {
        let old = self.home.iter().map(|it| it.join(".icons"));
        old.chain(self.data.iter().map(|it| it.join("icons"))).collect()
    }

    /// The folders with icons that belong to no theme.
    pub(crate) fn pixmaps(&self) -> impl Iterator<Item = PathBuf> {
        self.data.iter().map(|it| it.join("pixmaps"))
    }
}

/// The folder in which a program starts that does not say where.
pub fn home() -> PathBuf {
    var_os("HOME").map(PathBuf::from).filter(|it| it.is_dir()).unwrap_or_else(|| Path::new("/").to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(variables: &[(&str, &str)]) -> Vec<String> {
        let folders = Folders::from(&|name| variables.iter().find(|it| it.0 == name).map(|it| it.1.into()));
        folders.data.iter().map(|it| it.to_str().unwrap().to_string()).collect()
    }

    #[test]
    fn the_usual_folders_are_known() {
        let system = ["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"];
        let own =
            ["/home/a/.local/share", "/usr/local/share", "/usr/share", "/home/a/.local/share/flatpak/exports/share"];
        assert_eq!(data(&[("HOME", "/home/a")]), [own.as_slice(), &system].concat());
        assert_eq!(data(&[]), [["/usr/local/share", "/usr/share"], system].concat());
    }

    #[test]
    fn what_somebody_says_counts_and_nothing_counts_twice() {
        let said = [
            ("HOME", "/home/a"),
            ("XDG_DATA_HOME", "/own"),
            ("XDG_DATA_DIRS", "/var/lib/flatpak/exports/share::here:/usr/share:/own"),
        ];
        let folders = [
            "/own",
            "/var/lib/flatpak/exports/share",
            "/usr/share",
            "/own/flatpak/exports/share",
            "/var/lib/snapd/desktop",
        ];
        assert_eq!(data(&said), folders);
        let folders = Folders::from(&|name| said.iter().find(|it| it.0 == name).map(|it| it.1.into()));
        let all = folders.defaults("a.list");
        let first = ["/home/a/.config/plumora-a.list", "/home/a/.config/a.list", "/etc/xdg/plumora-a.list"];
        assert_eq!(all[..3], first.map(PathBuf::from));
        assert_eq!(all.last(), Some(&PathBuf::from("/var/lib/snapd/desktop/applications/a.list")));
    }
}
