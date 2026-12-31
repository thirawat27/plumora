//! `plumora-ask`, which asks for the password when something needs more rights. It is a program of its own, so that the
//! password is in no other one: it goes to the helper of polkit and nowhere else.

mod agent;
mod asked;
mod bell;
mod helper;
mod request;
mod users;
mod window;

use std::process::ExitCode;

use plumora_base::complain;

use rustix::process::{DumpableBehavior, set_dumpable_behavior};

fn main() -> ExitCode {
    // So that no other program of this user can look for the password in its memory, and no crash writes it down.
    if let Err(error) = set_dumpable_behavior(DumpableBehavior::NotDumpable) {
        complain!("plumora-ask: other programs can look into this one: {error}");
    }
    let run = || {
        let (sender, heard) = bell::pair().map_err(|error| error.to_string())?;
        agent::start(None, sender.clone());
        plumora_look::run(&mut window::Asking::new(sender, heard))
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-ask: {error}");
            ExitCode::FAILURE
        }
    }
}
