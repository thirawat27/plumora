//! `plumora-desk`, what lies behind all windows.

mod desk;
mod night;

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
