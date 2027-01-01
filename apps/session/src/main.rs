//! `plumora-session`, which the login screen starts. It starts the window manager, tells the rest of the system where it
//! is, starts what else belongs to the desktop, and ends with the window manager.

mod asked;
mod casts;
mod companions;
mod crashed;
mod door;
mod kept;
mod locker;
mod margins;
mod own_place;
mod shots;
mod surroundings;
mod window_manager;

use std::process::ExitCode;
use std::sync::Arc;

use plumora_base::complain;

use casts::Casts;
use door::Door;
use locker::Locker;
use shots::Shots;

const HELP: &str = "\
plumora-session

Starts the desktop Plumora on the console on which it runs. A login screen lists it as Plumora.

While it runs, `plumora leave`, `plumora lock`, `plumora restart` and `plumora shot` tell it what to do.

  --help      shows this
  --version   shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words.as_slice() {
        [] => {}
        ["--help"] => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        ["--version"] => {
            println!("plumora {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            complain!("{HELP}");
            return ExitCode::from(2);
        }
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-session: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let (door, side_of_manager) = Door::new().map_err(|error| format!("cannot make a socket: {error}"))?;
    let manager = window_manager::start(&side_of_manager)?;
    // So that the door notices when the window manager has gone.
    drop(side_of_manager);
    let mut surroundings = surroundings::of(manager.places());
    surroundings::tell(&surroundings);
    // This is not for the services of the person, which may outlive the session.
    surroundings.extend(own_place::data());
    surroundings.extend(margins::config());
    let door = Arc::new(door);
    crashed::follow(&manager.places().wayland);
    let companions = companions::start(&surroundings, &door);
    let locker = Locker::new(&surroundings, Arc::clone(&door));
    let casts = Arc::new(Casts::new(&surroundings, Arc::clone(&door), Arc::clone(&locker)));
    let shots = Shots::new(&surroundings, (door, Arc::clone(&locker), Arc::clone(&casts)));
    let asked = asked::listen(&manager.places().wayland, companions, (locker, shots, casts), manager.end());
    let ended = manager.wait();
    drop(asked);
    surroundings::forget();
    ended
}
