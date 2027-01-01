//! Opens the settings, and folders in the program for them.

use std::ffi::OsString;
use std::path::Path;

use plumora_programs::{Start, StartError, Target, open, run};

use crate::installed::Programs;

/// At this page, or at the first one.
pub fn open_settings(page: &str) -> Result<(), StartError> {
    ask("settings", Some(page).filter(|page| !page.is_empty()))
}

pub fn open_tasks() -> Result<(), StartError> {
    ask("tasks", None)
}

/// Lets somebody draw on the screen, or ends it.
pub fn open_drawing() -> Result<(), StartError> {
    ask("draw", None)
}

/// With the command of the desktop.
fn ask(what: &str, more: Option<&str>) -> Result<(), StartError> {
    // It can be installed in a folder that no shell looks into: then it is beside this program.
    let own = std::env::current_exe().ok();
    let beside = own.as_deref().and_then(Path::parent).into_iter().flat_map(|folder| {
        [folder.join("plumora"), folder.join("../../bin/plumora")].into_iter().filter(|path| path.is_file())
    });
    let command = beside.map(OsString::from).next().unwrap_or_else(|| "plumora".into());
    let mut words = vec![command, what.into()];
    words.extend(more.map(OsString::from));
    run(&words)
}

pub fn open_folder(path: &Path, programs: &Programs) -> Result<(), StartError> {
    let targets = [Target::File(path.to_path_buf())];
    match programs.called("files").filter(|program| program.opens_files()) {
        Some(program) => program.start(&Start { targets: &targets, ..Start::default() }),
        None => open(path),
    }
}
