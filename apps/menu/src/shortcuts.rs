//! The shortcuts to programs on the desktop.

use std::path::PathBuf;

use plumora_base::complain;
use plumora_files::trash;
use plumora_look::programs::{Program, desktop_folder, put_program, shortcut_of};

fn folder() -> Option<PathBuf> {
    desktop_folder(&|name| std::env::var_os(name))
}

/// Whether there is one to this program, or nothing if nobody has a folder for them.
pub fn is_there(id: &str) -> Option<bool> {
    Some(shortcut_of(&folder()?, id).symlink_metadata().is_ok())
}

/// One that goes lies in the trash, because somebody may have changed it.
pub fn set(program: &Program, is: bool) {
    let Some(folder) = folder() else { return };
    let done = match is {
        true => put_program(&folder, program).map(drop),
        false => trash(&shortcut_of(&folder, &program.id)).map(drop),
    };
    if let Err(error) = done {
        complain!("plumora-menu: {}: {error}", program.id);
    }
}
