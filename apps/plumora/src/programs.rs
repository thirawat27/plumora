//! Starting programs.

use std::io::Write;
use std::process::Command;

use plumora_base::complain;
use plumora_link::Act;
use plumora_programs::{Defaults, Folders, Role, Start, installed, own_folder, startup};
use plumora_settings::Settings;
use serde_json::json;

use crate::daemon;
use crate::failure::Failure;

/// The daemon does it where there is one, because it stays and hears what becomes of the program.
pub fn start(name: &str) -> Result<(), Failure> {
    match daemon::talk() {
        Ok(mut talk) => Ok(talk.act(Act::Start(name.into()))?),
        Err(_) => start_here(name),
    }
}

fn start_here(name: &str) -> Result<(), Failure> {
    let folders = Folders::of_session();
    let all = installed(&folders, &[]);
    let defaults = Defaults::read(&folders);
    let known = all.iter().find(|program| program.id == name);
    let program = known.or_else(|| defaults.of(Role::called(name)?, &all));
    let program = program.ok_or_else(|| Failure::Failed(format!("no program is called {name}")))?;
    program.start(&Start::default()).map_err(|error| Failure::Failed(error.to_string()))
}

pub fn startup_list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for one in startup(&Folders::of_session(), &[]) {
        if json {
            writeln!(out, "{}", json!({ "program": one.program.id, "name": one.program.name, "on": one.is_on }))?;
        } else {
            writeln!(out, "{:<3}  {}  {}", if one.is_on { "on" } else { "off" }, one.program.id, one.program.name)?;
        }
    }
    Ok(())
}

/// At the first login: nobody has chosen anything, and nobody was asked before.
fn welcome() {
    let folder = own_folder(&|name| std::env::var_os(name), "XDG_STATE_HOME", ".local/state");
    let Some(asked) = folder.map(|folder| folder.join("plumora/welcomed")) else { return };
    let has_chosen = Settings::place().is_ok_and(|place| place.exists());
    if asked.exists() || has_chosen {
        return;
    }
    // First, so that nobody is asked at every login when something goes wrong with it.
    if let Err(error) = plumora_base::write_whole(&asked, b"") {
        complain!("plumora: {}: {error}", asked.display());
        return;
    }
    if let Err(error) = Command::new(plumora_base::place_of("plumora-settings")).arg("--welcome").spawn() {
        complain!("plumora: nobody is welcomed: {error}");
    }
}

/// One that does not start does not hold up the others.
pub fn startup_run() {
    welcome();
    if daemon::act(Act::Startup).is_ok() {
        return;
    }
    for one in startup(&Folders::of_session(), &[]).into_iter().filter(|one| one.is_on) {
        if let Err(error) = one.program.start(&Start::default()) {
            complain!("plumora: {error}");
        }
    }
}
