//! `plumora-tasks`, the task manager: what runs, how much it needs, where it may run, and a way to end it.

mod about;
mod bar;
mod before;
mod card;
mod columns;
mod computer;
mod does;
mod ending;
mod foot;
mod gauges;
mod history;
mod kept;
mod keys;
mod lay;
mod list;
mod menus;
mod only;
mod people;
mod places;
mod rows;
mod sensors;
mod state;
mod tree;
mod window;

use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::link::{Act, Talk, socket};

use state::Tasks;
use window::NAME;

fn main() -> ExitCode {
    // One window is enough, and it comes to the front.
    let only = only::only();
    if only.is_none() {
        let talk = socket().ok().and_then(|place| Talk::begin(&place).ok());
        if talk.is_some_and(|mut talk| talk.act(Act::Raise(NAME.into())).is_ok()) {
            return ExitCode::SUCCESS;
        }
    }
    match plumora_look::run(&mut Tasks::load()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-tasks: {error}");
            ExitCode::FAILURE
        }
    }
}
