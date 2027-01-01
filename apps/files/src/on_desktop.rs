//! Shortcuts to files, folders and programs on the desktop.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use plumora_base::complain;
use plumora_look::Desktop;
use plumora_look::programs::{Goal, Program, Shortcut, desktop_folder, put_program};
use plumora_look::words::to_say;

use crate::notice::Notice;

fn folder() -> Option<PathBuf> {
    desktop_folder(&|name| std::env::var_os(name))
}

/// Somewhere else than the folder that is seen.
pub fn can(seen: Option<&Path>) -> bool {
    folder().is_some_and(|folder| seen != Some(folder.as_path()))
}

/// Says how it went.
pub fn put(files: &[PathBuf], desktop: &Desktop) -> Notice {
    let Some(folder) = folder() else { return Notice::new(desktop.words.say("There is no folder for the desktop.")) };
    let mut all_done = true;
    for file in files {
        if let Err(error) = put_one(&folder, file, desktop.programs.all()) {
            complain!("plumora-files: no shortcut: {error}");
            all_done = false;
        }
    }
    let text =
        if all_done { to_say("It is on the desktop now.") } else { to_say("Not everything came onto the desktop.") };
    Notice::new(desktop.words.say(text))
}

/// A file that only looks like a program is never made one: only one that is installed starts from there.
fn put_one(folder: &Path, file: &Path, programs: &[Program]) -> io::Result<()> {
    if let Some(program) = programs.iter().find(|program| program.file == file) {
        return match put_program(folder, program) {
            Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(error),
            _ => Ok(()),
        };
    }
    let name = file.file_name().ok_or(ErrorKind::InvalidInput)?.to_string_lossy().into_owned();
    Shortcut { name, icon: String::new(), goal: Goal::File(file.to_path_buf()) }.make(folder).map(drop)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use plumora_look::programs::Program;

    use super::put_one;
    use crate::testing::Disk;

    #[test]
    fn only_an_installed_program_can_start_from_the_desktop() {
        let (disk, desktop) = (Disk::new("shortcut"), Disk::new("shortcut-desktop"));
        let text = "[Desktop Entry]\nType=Application\nName=A\nExec=sh\n";
        fs::write(disk.path("a.desktop"), text).unwrap();
        fs::write(disk.path("odd.desktop"), text).unwrap();
        let programs = [Program::read(&disk.path("a.desktop"), &[]).unwrap()];
        for name in ["a.desktop", "a.desktop", "odd.desktop"] {
            put_one(&desktop.0, &disk.path(name), &programs).unwrap();
        }
        let mode = |name: &str| fs::metadata(desktop.path(name)).unwrap().permissions().mode() & 0o111;
        assert_eq!((mode("a.desktop"), mode("odd.desktop")), (0o111, 0));
        assert!(desktop.path("odd.desktop").is_symlink() && !desktop.path("a.desktop").is_symlink());
        assert_eq!(fs::read_dir(&desktop.0).unwrap().count(), 2);
    }
}
