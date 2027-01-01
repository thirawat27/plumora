//! All settings as one file, for another computer.

use std::io::Write;
use std::path::Path;

use plumora_base::{clean_to, complain, write_whole};
use plumora_programs::{home, own_folder};
use plumora_settings::{Arrival, move_back, move_in, pack_all};
use serde_json::{Map, json};

use crate::failure::Failure;
use crate::setting::{as_json, load, plain};

const LONGEST: usize = 100;

pub fn save(file: &str) -> Result<(), Failure> {
    let parcel = pack_all(&load()?, &home());
    write_whole(Path::new(file), parcel.text.as_bytes()).map_err(|error| failed(file, &error.to_string()))?;
    for left in parcel.left {
        complain!("plumora: this is not in it: {left}");
    }
    Ok(())
}

/// What it would change.
pub fn show(out: &mut impl Write, file: &str, json: bool) -> Result<(), Failure> {
    let arrival = read(file)?;
    let changes = arrival.changes(&load()?, true);
    if json {
        let all: Map<_, _> = changes
            .iter()
            .map(|one| (one.name.into(), json!({ "before": as_json(&one.before), "after": as_json(&one.after) })))
            .collect();
        let commands: Vec<_> =
            arrival.commands.iter().map(|(keys, does)| json!({ "keys": keys, "does": does })).collect();
        writeln!(out, "{}", json!({ "changes": all, "commands": commands, "skipped": arrival.skipped }))?;
        return Ok(());
    }
    let wide = changes.iter().map(|change| change.name.len()).max().unwrap_or_default();
    for change in &changes {
        let [before, after] = [&change.before, &change.after].map(|value| clean_to(&plain(value), LONGEST));
        writeln!(out, "{:wide$}  {before} -> {after}", change.name)?;
    }
    if changes.is_empty() {
        writeln!(out, "everything is like that already")?;
    }
    for (keys, does) in &arrival.commands {
        writeln!(out, "only with --commands: {} runs `{}`", clean_to(keys, LONGEST), clean_to(does, LONGEST))?;
    }
    for name in &arrival.skipped {
        writeln!(out, "left out: {name}")?;
    }
    Ok(())
}

/// The desktop sees the new file with the settings by itself.
pub fn open(out: &mut impl Write, file: &str, with_commands: bool) -> Result<(), Failure> {
    let arrival = read(file)?;
    let count = arrival.changes(&load()?, with_commands).len();
    let data = own_folder(&|name| std::env::var_os(name), "XDG_DATA_HOME", ".local/share");
    let pictures = data.ok_or_else(|| Failure::Failed("HOME is not set".into()))?.join("plumora/pictures");
    move_in(&arrival, &pictures, with_commands).map_err(|why| failed(file, &why))?;
    writeln!(out, "{count} settings are another now. `plumora move back` makes them as they were")?;
    if !with_commands && !arrival.commands.is_empty() {
        writeln!(out, "the keys that run a command stayed away: see `plumora move show`")?;
    }
    Ok(())
}

pub fn back() -> Result<(), Failure> {
    move_back().map_err(Failure::Failed)
}

fn read(file: &str) -> Result<Arrival, Failure> {
    Arrival::open(Path::new(file)).map_err(|why| failed(file, &why))
}

fn failed(file: &str, why: &str) -> Failure {
    Failure::Failed(format!("{file}: {why}"))
}
