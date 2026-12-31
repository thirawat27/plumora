//! `plumora-bar`, the bar at the edge of the screen. For now it is a trial: programs that can be started, and the clock.

mod bar;
mod clock;
mod programs;

use std::process::ExitCode;

fn main() -> ExitCode {
    // Until the settings say it.
    let dark = std::env::args().any(|word| word == "--dark");
    match plumora_look::run(&mut bar::Bar { dark }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-bar: {error}");
            ExitCode::FAILURE
        }
    }
}
