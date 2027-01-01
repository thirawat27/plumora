//! Programs that are opened together.

use std::io::Write;

use plumora_base::complain;
use plumora_link::{Act, WorkAct};
use plumora_settings::{Kind, PROGRAM_SETS, ProgramSet, Sets, Work, keep as put};
use serde_json::json;

use crate::daemon::act;
use crate::failure::Failure;
use crate::programs::start;
use crate::setting::{change, load};

pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for set in load()?.get(&PROGRAM_SETS) {
        if json {
            let mut line = json!({ "name": set.name, "programs": set.programs });
            if let Some(work) = &set.work {
                line["work"] = json!({ "spaces": work.spaces, "wallpaper": work.wallpaper, "quiet": work.quiet });
            }
            writeln!(out, "{line}")?;
        } else {
            let kind = if set.work.is_some() { "  (work)" } else { "" };
            writeln!(out, "{}{kind}  {}", set.name, set.programs.join(" "))?;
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

/// Lets somebody choose one on the screen.
pub fn choose() -> Result<(), Failure> {
    act(Act::Work(WorkAct::Choose))
}

/// Windows that do not belong to it are asked to close first, and the screen shows those that stay.
pub fn switch(name: &str) -> Result<(), Failure> {
    if known(name)?.iter().any(|set| set.name == name && set.work.is_none()) {
        let why = format!("{name} only opens programs: `plumora sets open`, or `plumora sets save` for how it is now");
        return Err(Failure::Asked(why));
    }
    act(Act::Work(WorkAct::Switch(name.into())))
}

/// The start menu knows the windows, so it does it.
pub fn save(name: &str) -> Result<(), Failure> {
    if ProgramSet::of_work(name, [], Work::default()).is_none() {
        return Err(Failure::Asked("a set has to have a name".into()));
    }
    act(Act::Work(WorkAct::Save(name.trim().into())))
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
