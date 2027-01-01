//! `plumora-tasks`, the task manager: what runs, how much it needs, where it may run, and a way to end it.

mod ending;
mod gauges;
mod list;
mod only;
mod places;
mod rows;
mod sensors;
mod window;

use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::link::{Act, Talk, socket};

use window::{NAME, Tasks};

fn main() -> ExitCode {
    // One window is enough, and it comes to the front.
    let only = only::only();
    if only.is_none() {
        let talk = socket().ok().and_then(|place| Talk::begin(&place).ok());
        if talk.is_some_and(|mut talk| talk.act(Act::Raise(NAME.into())).is_ok()) {
            return ExitCode::SUCCESS;
        }
    }
    match plumora_look::run(&mut Tasks::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-tasks: {error}");
            ExitCode::FAILURE
        }
    }
}
