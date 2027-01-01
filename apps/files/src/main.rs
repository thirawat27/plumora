//! `plumora-files`, the program for files and folders.

mod acts;
mod ahead;
mod aside;
mod bell;
mod commands;
mod dialogs;
mod does;
mod drives;
mod entry;
mod foot;
mod ground;
mod hands;
mod keys;
mod lay;
mod menus;
mod naming;
mod notice;
mod on_desktop;
mod over;
mod pane;
mod reader;
mod settled;
mod shortcuts;
mod show;
mod side;
mod small;
mod state;
#[cfg(test)]
mod testing;
mod top;
mod window;
mod work;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::programs::home;

use state::{Files, NAME};

/// What somebody has typed after the name of the program.
#[derive(Debug, Default, PartialEq)]
struct Wanted {
    folders: Vec<PathBuf>,
    /// These are chosen in their folder.
    chosen: Vec<PathBuf>,
    /// And their properties are shown.
    is_about: bool,
}

/// Folders are opened, each in a tab, and files are shown in theirs. `--select` shows a folder in its own too, and
/// `--properties` what something is.
fn wanted(words: impl Iterator<Item = OsString>, here: &Path) -> Wanted {
    let (mut wanted, mut selects) = (Wanted::default(), false);
    for word in words {
        match word.to_str() {
            Some("--select") => selects = true,
            Some("--properties") => (selects, wanted.is_about) = (true, true),
            Some("") => {}
            text => {
                let typed = text.and_then(|text| top::typed_place(text, &home(), here));
                let path = typed.unwrap_or_else(|| here.join(&word));
                let is_shown = selects || path.metadata().is_ok_and(|is| !is.is_dir());
                let folder = path.parent().filter(|_| is_shown).unwrap_or(&path).to_path_buf();
                if !wanted.folders.contains(&folder) {
                    wanted.folders.push(folder);
                }
                wanted.chosen.extend(is_shown.then_some(path));
            }
        }
    }
    wanted
}

fn main() -> ExitCode {
    let here = std::env::current_dir().unwrap_or_else(|_| home());
    let Wanted { folders, chosen, is_about } = wanted(std::env::args_os().skip(1), &here);
    let about = if is_about { chosen.clone() } else { Vec::new() };
    let mut files = match Files::new(folders, &chosen, about) {
        Ok(files) => files,
        Err(error) => {
            complain!("{NAME}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let result = plumora_look::run(&mut files);
    files.finish();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("{NAME}: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Wanted, wanted};
    use crate::testing::Disk;

    #[test]
    fn folders_open_and_files_are_shown_in_theirs() {
        let disk = Disk::new("main");
        std::fs::create_dir(disk.path("a")).unwrap();
        std::fs::write(disk.path("b"), "").unwrap();
        let of = |words: &[&str]| wanted(words.iter().map(Into::into), &disk.0);
        let is = |folders: &[&Path], chosen: &[&Path], is_about| Wanted {
            folders: folders.iter().map(|it| it.to_path_buf()).collect(),
            chosen: chosen.iter().map(|it| it.to_path_buf()).collect(),
            is_about,
        };
        let (a, b) = (disk.path("a"), disk.path("b"));
        assert_eq!(of(&["a", "b"]), is(&[&a, &disk.0], &[&b], false));
        assert_eq!(of(&["--select", "a"]), is(&[&disk.0], &[&a], false));
        assert_eq!(of(&["--properties", "a", "b"]), is(&[&disk.0], &[&a, &b], true));
        assert_eq!(of(&[]), Wanted::default());
    }
}
