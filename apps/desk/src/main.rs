//! `plumora-desk`, what lies behind all windows.

mod desk;
mod night;
mod paper;
mod sky;

use std::process::ExitCode;

fn main() -> ExitCode {
    match plumora_look::run(&mut desk::Desk::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-desk: {error}");
            ExitCode::FAILURE
        }
    }
}
