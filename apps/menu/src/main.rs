//! `plumora-menu`, the start menu. It waits without anything on the screen until somebody wants it.

mod act;
mod corner;
mod disk;
mod entries;
mod field;
mod files;
mod found;
mod grid;
mod kinds;
mod launcher;
mod pages;
mod pictures;
mod used;
mod view;

use std::process::ExitCode;

use plumora_base::complain;

fn main() -> ExitCode {
    match plumora_look::run(&mut launcher::Launcher::new()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-menu: {error}");
            ExitCode::FAILURE
        }
    }
}
