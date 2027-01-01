//! `plumora-shortcut`: the window that makes a shortcut on the desktop, or changes one that is there.

mod form;
mod list;
mod sheet;
mod window;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::programs::desktop_folder;

use window::Window;

fn main() -> ExitCode {
    let words: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let window = match words.as_slice() {
        [] => desktop_folder(&|name| std::env::var_os(name)).map(Window::new).ok_or("there is no desktop folder"),
        [file] => {
            std::path::absolute(file).ok().filter(|file| is_there(file)).map(Window::of).ok_or("there is no such file")
        }
        _ => Err("plumora shortcut [the one that is changed]"),
    };
    let shown = window.map_err(str::to_string).and_then(|mut window| plumora_look::run(&mut window));
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            complain!("plumora: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Also a link that leads nowhere any more: somebody wants to mend it.
fn is_there(file: &Path) -> bool {
    file.symlink_metadata().is_ok()
}
