//! `plumora-greeter`, the login screen for greetd. greetd starts it as a user who may do nothing else, and asks PAM. This
//! program only shows who can log in, passes on what somebody types, and says which desktop is to begin.

mod aloud;
mod asked;
mod bar;
mod greeter;
mod kept;
mod launcher;
mod people;
mod power;
mod protocol;
mod shown;
mod system;
mod talk;
mod view;

use std::process::ExitCode;

use plumora_base::{bell, complain};
use rustix::process::{DumpableBehavior, Signal, set_dumpable_behavior, set_parent_process_death_signal};

const HELP: &str = "\
plumora-greeter

The login screen of Plumora. greetd starts it, with this line in /etc/greetd/config.toml:

  [default_session]
  command = \"plumora-greeter\"

docs/greeter.md says how to switch it on, and how to switch it off again.

  show        only the screen, in the window manager that runs already
  --help      shows this
  --version   shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] => launcher::run(),
        [launcher::SHOW] => show(),
        ["--help"] => {
            println!("{HELP}");
            Ok(())
        }
        ["--version"] => {
            println!("plumora {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            complain!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-greeter: {error}");
            ExitCode::FAILURE
        }
    }
}

fn show() -> Result<(), String> {
    // So that no other program of this user can look for the password in its memory, and no crash writes it down.
    if let Err(error) = set_dumpable_behavior(DumpableBehavior::NotDumpable) {
        complain!("plumora-greeter: other programs can look into this one: {error}");
    }
    // Without the one that has started it, nobody would end it.
    let _ = set_parent_process_death_signal(Some(Signal::TERM));
    let (bell, heard) = bell().map_err(|error| error.to_string())?;
    let mut greeter = greeter::Greeter::new(bell, heard);
    plumora_look::run(&mut greeter)?;
    if greeter.has_begun() { Ok(()) } else { Err("the window manager has gone".to_string()) }
}
