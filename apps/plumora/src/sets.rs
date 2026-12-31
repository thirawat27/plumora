//! Programs that are opened together.

use std::io::Write;

use plumora_base::complain;
use plumora_settings::{Kind, PROGRAM_SETS, ProgramSet, Sets, keep as put};
use serde_json::json;

use crate::failure::Failure;
use crate::programs::start;
use crate::setting::{change, load};

pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for set in load()?.get(&PROGRAM_SETS) {
        if json {
            writeln!(out, "{}", json!({ "name": set.name, "programs": set.programs }))?;
        } else {
            writeln!(out, "{}  {}", set.name, set.programs.join(" "))?;
        }
    }
    Ok(())
}

/// One that does not start does not hold up the others.
pub fn open(name: &str) -> Result<(), Failure> {
    let sets = known(name)?;
    let programs = sets.iter().find(|set| set.name == name).map(|set| set.programs.as_slice()).unwrap_or_default();
    let mut failed = 0;
    for program in programs {
        if let Err(Failure::Asked(why) | Failure::Failed(why)) = start(program) {
            complain!("plumora: {why}");
            failed += 1;
        }
    }
    if failed > 0 {
        return Err(Failure::Failed(format!("{failed} of {} did not start", programs.len())));
    }
    Ok(())
}

pub fn keep(name: &str, programs: &[&str]) -> Result<(), Failure> {
    let set = ProgramSet::new(name, programs.iter().copied())
        .ok_or_else(|| Failure::Asked("a set has to have a name, and the ids of its programs".into()))?;
    let mut sets = load()?.get(&PROGRAM_SETS);
    put(&mut sets, set);
    write(&sets)
}

pub fn forget(name: &str) -> Result<(), Failure> {
    let mut sets = known(name)?;
    sets.retain(|set| set.name != name);
    write(&sets)
}

/// All of them, if there is one with this name.
fn known(name: &str) -> Result<Vec<ProgramSet>, Failure> {
    let sets = load()?.get(&PROGRAM_SETS);
    if sets.iter().any(|set| set.name == name) {
        return Ok(sets);
    }
    Err(Failure::Asked(format!("there is no set {name}: `plumora sets` shows all of them")))
}

fn write(sets: &Vec<ProgramSet>) -> Result<(), Failure> {
    change(PROGRAM_SETS.name, &Sets.write(sets).to_string())
}
