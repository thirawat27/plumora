//! The colors of a screen: HDR, and the profile of one that was measured.

use std::path::PathBuf;

use alovira::Ui;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{one_of_said, row, toggle};
use crate::tint::{Known, part, with};

pub const HDR: &str = to_say("HDR");
pub const PROFILE: &str = to_say("Color profile");

/// Where programs put the profiles of one person.
const OWN: &str = "~/.local/share/icc";

/// The rows of one screen. `line` is what the settings say of it.
pub fn draw(ui: &mut Ui, here: &mut Here, known: &Known, screen: &str, line: &mut String) {
    let is_hdr = part(line, "hdr").is_some_and(|is| ["on", "yes", "true"].iter().any(|it| it.eq_ignore_ascii_case(is)));
    if is_hdr || known.has_hdr(screen) {
        let (name, note) = (here.say(HDR), here.say("More colors and brighter light in films and games that have it"));
        row(ui, here, &name, &note, |ui, _| {
            if let Some(is) = toggle(ui, &name, is_hdr) {
                *line = with(line, "hdr", is.then_some("on"));
            }
        });
    }
    // The window manager does not use it together with HDR.
    if is_hdr {
        return;
    }
    let now = part(line, "profile").filter(|is| !is.eq_ignore_ascii_case("none")).map(PathBuf::from);
    let mut all = known.profiles.clone();
    if let Some(now) = now.as_ref().filter(|now| !all.contains(now)) {
        all.push(now.clone());
    }
    let called = |path: &PathBuf| path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let names: Vec<String> = std::iter::once(here.say("No profile")).chain(all.iter().map(called)).collect();
    let mut chosen = now.and_then(|now| all.iter().position(|it| *it == now)).map_or(0, |place| place + 1);
    let note = here.fill("For a screen that was measured. ICC files in {folder} are here", &[("folder", OWN)]);
    let name = here.say(PROFILE);
    row(ui, here, &name, &note, |ui, _| {
        if one_of_said(ui, &name, &mut chosen, &names) {
            let path = chosen.checked_sub(1).and_then(|place| all[place].to_str());
            *line = with(line, "profile", path);
        }
    });
}
