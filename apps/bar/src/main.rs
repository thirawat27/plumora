//! `plumora-bar`, the bars at the edges of the screens.

mod answers;
mod away;
mod badges;
mod bars;
mod card;
mod casts;
mod clock;
mod entries;
mod keys;
mod notices;
mod order;
mod panel;
mod parts;
mod programs;
mod rail;
mod spaces;
mod spare;
mod status;
mod teller;
mod tray;
mod wheel;
mod windows;

use std::process::ExitCode;

use plumora_base::complain;

fn main() -> ExitCode {
    match plumora_look::run(&mut bars::Bars::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-bar: {error}");
            ExitCode::FAILURE
        }
    }
}
