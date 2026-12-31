//! `plumora-bar`, the bars at the edges of the screens.

mod away;
mod bars;
mod clock;
mod entries;
mod order;
mod parts;
mod programs;
mod rail;
mod spaces;
mod teller;
mod windows;

use std::process::ExitCode;

fn main() -> ExitCode {
    match plumora_look::run(&mut bars::Bars::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-bar: {error}");
            ExitCode::FAILURE
        }
    }
}
