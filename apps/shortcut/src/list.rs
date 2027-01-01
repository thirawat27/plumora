//! What can be chosen: programs, files, and icons.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use plumora_files::{as_people_read, title};
use plumora_look::files::{FOLDER, of_file};
use plumora_look::programs::Program;
use plumora_look::{Desktop, Icon};

use crate::form::path;

/// Nobody reads on. With more letters others come.
const MOST: usize = 300;
/// More are never looked at in one folder.
const MOST_READ: usize = 5000;
const PICTURES: [&str; 3] = ["png", "svg", "svgz"];

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Program(Box<Program>),
    /// What stands in the field then, and whether one goes into it.
    Path(String, bool),
    /// The name of an icon, or its file.
    Icon(String),
}

#[derive(Clone, Debug)]
pub struct One {
    pub what: What,
    pub title: String,
    pub icon: Icon,
}

/// Those that people start, by their names.
pub fn programs(wanted: &str, desktop: &Desktop, pixels: u32) -> Vec<One> {
    let sought = wanted.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&sought);
    let all = desktop.programs.all().iter().filter(|it| it.is_shown && (has(&it.name) || has(&it.plain_name)));
    let one = |program: &Program| One {
        what: What::Program(Box::new(program.clone())),
        title: program.name.clone(),
        icon: desktop.programs.icon(program, pixels),
    };
    sorted(all.map(one).collect())
}

/// What is in the folder that is written, as far as it begins like the rest: `~/Mus` has all of the home folder with that
/// in its name. Folders come first, and hidden ones only after a dot.
pub fn files(wanted: &str, only_pictures: bool) -> Vec<One> {
    let wanted = if wanted.trim().is_empty() { "~/" } else { wanted.trim_start() };
    let at = wanted.rfind('/').map_or(0, |at| at + 1);
    let (folder, rest) = wanted.split_at(at);
    let sought = rest.to_lowercase();
    let Ok(all) = std::fs::read_dir(path(folder)) else { return Vec::new() };
    let one = |file: PathBuf| {
        let name = file.file_name()?.to_str()?;
        let (known, is_hidden) = (name.to_lowercase(), sought.starts_with('.'));
        let is_it =
            if is_hidden { known.starts_with(&sought) } else { !known.starts_with('.') && known.contains(&sought) };
        if !is_it {
            return None;
        }
        let is_folder = file.is_dir();
        let is_picture = file.extension().is_some_and(|end| PICTURES.iter().any(|it| end.eq_ignore_ascii_case(it)));
        if only_pictures && !is_folder && !is_picture {
            return None;
        }
        let whole = format!("{folder}{name}");
        let (what, icon) = match is_folder {
            true => (What::Path(whole + "/", true), Icon::Drawing(FOLDER)),
            false if only_pictures => (What::Icon(file.to_str()?.to_string()), Icon::File(file.as_path().into(), 0)),
            false => (What::Path(whole, false), Icon::Drawing(of_file(&file))),
        };
        Some(One { what, title: title(file.file_name()?), icon })
    };
    let all = sorted(all.take(MOST_READ).flatten().filter_map(|entry| one(entry.path())).collect());
    let (mut folders, files): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|one| matches!(one.what, What::Path(_, true)));
    folders.extend(files);
    folders
}

/// The icons of all programs, or the pictures of a folder as soon as one is written.
pub fn icons(wanted: &str, desktop: &Desktop, pixels: u32) -> Vec<One> {
    if wanted.trim_start().starts_with(['/', '~']) {
        return files(wanted, true);
    }
    let mut known = BTreeSet::new();
    let mut all = programs(wanted, desktop, pixels);
    all.retain_mut(|one| {
        let What::Program(program) = &one.what else { return false };
        let name = if program.icon.is_empty() { program.id.clone() } else { program.icon.clone() };
        let is_new = matches!(one.icon, Icon::File(..)) && known.insert(name.clone());
        one.what = What::Icon(name);
        is_new
    });
    all
}

/// The icon with this name, or in this file.
pub fn icon(name: &str, desktop: &Desktop, pixels: u32) -> Icon {
    match name {
        name if name.starts_with('/') && Path::new(name).is_file() => Icon::File(Path::new(name).into(), 0),
        name => desktop.programs.icon_called(name, pixels),
    }
}

fn sorted(mut all: Vec<One>) -> Vec<One> {
    all.sort_by(|one, other| as_people_read(&one.title, &other.title));
    all.truncate(MOST);
    all
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{What, files};

    #[test]
    fn a_path_shows_what_is_in_its_folder() {
        let disk = std::env::temp_dir().join(format!("plumora-list-{}", std::process::id()));
        fs::create_dir_all(disk.join("music")).unwrap();
        for name in ["b.txt", "Sea.PNG", ".hidden"] {
            fs::write(disk.join(name), "").unwrap();
        }
        let of = |rest: &str, only_pictures| {
            let all = files(&format!("{}/{rest}", disk.display()), only_pictures);
            all.into_iter().map(|one| one.title).collect::<Vec<_>>()
        };
        assert_eq!(of("", false), ["music", "b.txt", "Sea.PNG"]);
        assert_eq!(of("", true), ["music", "Sea.PNG"]);
        assert_eq!(
            (of("s", false), of(".", false)),
            (vec!["music".to_string(), "Sea.PNG".into()], vec![".hidden".into()])
        );
        assert!(of("none/", false).is_empty());
        let music = files(&format!("{}/mus", disk.display()), false).remove(0).what;
        assert_eq!(music, What::Path(format!("{}/music/", disk.display()), true));
        fs::remove_dir_all(&disk).unwrap();
    }
}
