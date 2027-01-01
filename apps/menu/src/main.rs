//! `plumora-menu`, the start menu and the panel on which somebody leaves. It waits without anything on the screen until somebody wants it.

mod act;
mod disk;
mod entries;
mod files;
mod found;
mod gone;
mod grid;
mod keys;
mod kinds;
mod known;
mod launcher;
mod leave;
mod leave_view;
mod leaving;
mod menus;
mod pages;
mod pictures;
mod quick;
mod sets;
mod shortcuts;
mod shots;
mod switches;
mod timers;
mod typed;
mod used;
mod veil;
mod view;
mod windows;
mod work;

use std::process::ExitCode;

use plumora_base::complain;

fn main() -> ExitCode {
    match plumora_look::run(&mut menus::Menus::new()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-menu: {error}");
            ExitCode::FAILURE
        }
    }
}
