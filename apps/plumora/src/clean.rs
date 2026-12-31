//! What is old, by the days that somebody has chosen.

use std::io::Write;

use plumora_files::{Kind, Old, Places, Rules, clean, old, shown};
use plumora_settings::{CLEAN_DOWNLOADS, CLEAN_KEPT, CLEAN_TRASH, Settings};
use serde_json::json;

use crate::failure::Failure;

fn found(places: &Places) -> Result<Vec<Old>, Failure> {
    let place = Settings::place().map_err(Failure::Failed)?;
    let settings = Settings::load(&place)?;
    let days = |setting| settings.get(setting) as u32;
    let rules = Rules { trash: days(&CLEAN_TRASH), downloads: days(&CLEAN_DOWNLOADS), kept: days(&CLEAN_KEPT) };
    if rules == Rules::default() {
        let why = "nothing is ever old: set `clean.trash`, `clean.downloads` or `clean.kept` to a number of days first";
        return Err(Failure::Asked(why.into()));
    }
    Ok(old(rules, places))
}

/// The largest first.
pub fn list(out: &mut impl Write, json: bool) -> Result<(), Failure> {
    for one in found(&Places::own())? {
        let kind = match one.kind {
            Kind::Trash => "trash",
            Kind::Download => "download",
            Kind::Kept => "kept",
        };
        if json {
            writeln!(out, "{}", json!({ "kind": kind, "path": one.path.to_string_lossy(), "size": one.size }))?;
        } else {
            writeln!(out, "{:>8}  {kind:<8}  {}", shown(one.size), one.path.display())?;
        }
    }
    Ok(())
}

pub fn now(out: &mut impl Write) -> Result<(), Failure> {
    let places = Places::own();
    let all = found(&places)?;
    let failed = clean(&all, &places);
    let stays = |one: &&Old| !failed.iter().any(|(path, _)| *path == one.path);
    let size = all.iter().filter(stays).map(|one| one.size).sum();
    writeln!(out, "{} old files and folders, {}", all.len() - failed.len(), shown(size))?;
    match failed.first() {
        None => Ok(()),
        Some((path, error)) => {
            Err(Failure::Failed(format!("{} of them stay, such as {}: {error}", failed.len(), path.display())))
        }
    }
}
