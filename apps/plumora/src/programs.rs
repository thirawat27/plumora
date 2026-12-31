//! Starting programs.

use std::io::Write;

use plumora_base::complain;
use plumora_programs::{Defaults, Folders, Role, Start, installed, startup};
use serde_json::json;

use crate::failure::Failure;

pub fn start(name: &str) -> Result<(), Failure> {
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

/// One that does not start does not hold up the others.
pub fn startup_run() {
    for one in startup(&Folders::of_session(), &[]).into_iter().filter(|one| one.is_on) {
        if let Err(error) = one.program.start(&Start::default()) {
            complain!("plumora: {error}");
        }
    }
}
