//! What goes by itself when it is old, and what that would be now.

use std::path::Path;

use alovira::Ui;
use plumora_files::{Kind, Old, Rules, shown};
use plumora_look::settings::{CLEAN_DOWNLOADS, CLEAN_KEPT, CLEAN_TRASH};
use plumora_look::words::to_say;

use crate::cleaning::Cleaning;
use crate::here::Here;
use crate::rows::{amount, card, number, press, row};

pub const CLEANING: &str = to_say("Clean up by itself");
pub const TRASH: &str = to_say("Empty the trash of what is older than");
pub const DOWNLOADS: &str = to_say("Put downloads into the trash after");
pub const KEPT: &str = to_say("Forget what programs keep to be faster after");

/// The largest of them say what it is about.
const MOST: usize = 6;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(CLEANING);
    here.heading(ui, &heading);
    let days = format!(" {}", here.say("days"));
    card(ui, here, |ui, here| {
        number(ui, here, TRASH, to_say("It is gone for good then. 0 is never"), &CLEAN_TRASH, &days);
        number(ui, here, DOWNLOADS, to_say("When nobody has opened them since"), &CLEAN_DOWNLOADS, &days);
        number(ui, here, KEPT, to_say("They make it again when they need it"), &CLEAN_KEPT, &days);
    });
    let rules = {
        let days = |setting| here.desktop.settings.get(setting) as u32;
        Rules { trash: days(&CLEAN_TRASH), downloads: days(&CLEAN_DOWNLOADS), kept: days(&CLEAN_KEPT) }
    };
    if rules == Rules::default() {
        here.computer.cleaning = None;
        return;
    }
    if here.computer.cleaning.as_ref().is_none_or(|it| !it.is_for(rules)) {
        here.computer.cleaning = Some(Cleaning::look(rules));
    }
    let Some(found) = here.computer.cleaning.as_ref().map(Cleaning::now) else { return };
    if !found.is_done {
        ui.ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    ui.space(12.0);
    card(ui, here, |ui, here| {
        let size = shown(found.all.iter().map(|one| one.size).sum());
        let count = found.all.len().to_string();
        let text = match (found.is_done, found.all.is_empty()) {
            (false, _) => here.say("Looking for what is old …"),
            (true, true) => here.say("Nothing is old now"),
            (true, false) => here.fill("{count} of them are old now: {size}", &[("count", &count), ("size", &size)]),
        };
        let note = if found.failed > 0 {
            here.fill("{count} of them could not go", &[("count", &found.failed.to_string())])
        } else {
            String::new()
        };
        row(ui, here, &text, &note, |_, _| ());
        for one in found.all.iter().take(MOST) {
            ui.keyed(&one.path, |ui| show(ui, here, one));
        }
    });
    if found.is_done && !found.all.is_empty() {
        ui.space(12.0);
        let name = here.say("Clean up now");
        if press(ui, here, &name) {
            here.computer.cleaning = here.computer.cleaning.as_ref().map(Cleaning::clean);
        }
    }
}

fn show(ui: &mut Ui, here: &mut Here, one: &Old) {
    let name = one.path.file_name().unwrap_or_default().to_string_lossy();
    let place = match one.kind {
        Kind::Trash => here.say("In the trash"),
        Kind::Download => here.say("Goes into the trash"),
        Kind::Kept => at_home(one.path.parent().unwrap_or(&one.path)),
    };
    row(ui, here, &name, &place, |ui, _| amount(ui, &shown(one.size)));
}

/// `~/.cache/…` is shorter.
fn at_home(path: &Path) -> String {
    let home = std::env::var_os("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(inside) => format!("~/{}", inside.display()),
        Err(_) => path.display().to_string(),
    }
}
