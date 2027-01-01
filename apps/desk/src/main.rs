//! `plumora-desk`, what lies behind all windows.

mod clock;
mod desk;
mod icons;
mod ink;
mod night;
mod shelf;
#[cfg(test)]
mod testing;
mod things;

use std::process::ExitCode;

use plumora_base::complain;

fn main() -> ExitCode {
    match plumora_look::run(&mut desk::Desk::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-desk: {error}");
            ExitCode::FAILURE
        }
    }
}
