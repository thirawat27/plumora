//! The programs of the start menu: their names, how they start, and whether they are in it.

use alovira::{TextField, Ui, Widgets};
use plumora_base::complain;
use plumora_look::programs::{Edit, Folders, Program};
use plumora_look::words::to_say;

use crate::edited::{Before, Edited};
use crate::here::Here;
use crate::rows::{at_start, card, row, toggle};

pub const TITLE: &str = to_say("Programs in the start menu");
const NAME: &str = to_say("Name");
const COMMAND: &str = to_say("Command");
const SHOWN: &str = to_say("Show it in the start menu");
const FIELD: f32 = 300.0;
/// More are found with more letters.
const MOST: usize = 12;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    let hint = here.say("Look for a program");
    let mut wanted = std::mem::take(&mut here.computer.entries.wanted);
    at_start(ui, here, &hint, |ui, _| ui.add(TextField::new(hint.as_str(), &mut wanted).search().width(280.0)));
    let sought = wanted.trim().to_lowercase();
    here.computer.entries.wanted = wanted;
    let changed = changed(here);
    let was = |id: &str| changed.iter().find(|(known, _)| known == id).map(|(_, was)| was.clone());
    let has = |text: &str| text.to_lowercase().contains(&sought);
    // Without a word there are only those that somebody has changed: a hidden one is found in no menu.
    let is_wanted = |it: &&Program| match was(&it.id) {
        // Somebody may still know it by its name from before.
        Some(was) => sought.is_empty() || has(&it.name) || has(&was.name),
        None => !sought.is_empty() && it.is_shown && (has(&it.name) || has(&it.plain_name)),
    };
    let mut found: Vec<Program> = here.desktop.programs.all().iter().filter(is_wanted).cloned().collect();
    found.sort_by_key(|program| program.name.to_lowercase());
    if found.is_empty() && sought.is_empty() {
        return;
    }
    ui.space(8.0);
    card(ui, here, |ui, here| {
        if found.is_empty() {
            let text = here.say("No program is called like that.");
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        for program in found.iter().take(MOST) {
            ui.keyed(&program.id, |ui| one(ui, here, program, was(&program.id)));
        }
    });
}

fn changed(here: &mut Here) -> Before {
    let all = here.desktop.programs.all();
    if let Some((_, changed)) = here.computer.entries.changed.as_ref().filter(|(known, _)| known == all) {
        return changed.clone();
    }
    let languages = here.desktop.words.language().names();
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let changed: Vec<_> = all.iter().filter_map(|it| Some((it.id.clone(), it.before_edit(&languages)?))).collect();
    here.computer.entries.changed = Some((all.to_vec(), changed.clone()));
    changed
}

fn one(ui: &mut Ui, here: &mut Here, program: &Program, was: Option<Edit>) {
    let edited = here.computer.entries.edited.take_if(|edited| edited.id == program.id);
    let Some(mut edited) = edited else {
        let note = if program.is_shown { String::new() } else { here.say("Hidden") };
        return row(ui, here, &program.name, &note, |ui, here| {
            if ui.button(&*here.say("Change")).clicked {
                let (id, to) = (program.id.clone(), program.edit());
                here.computer.entries.edited = Some(Edited { id, to, is_refused: false });
            }
        });
    };
    let (mut to, mut is_open) = (None, true);
    row(ui, here, &program.name, &program.id, |ui, here| {
        if let Some(was) = was
            && ui.button(&*here.say("As it was")).clicked
        {
            to = Some(was);
        }
        if ui.button(&*here.say("Cancel")).clicked {
            is_open = false;
        }
        if ui.prominent_button(&*here.say("Save")).clicked {
            to = Some(edited.to.clone());
        }
    });
    let name = here.say(NAME);
    row(ui, here, &name, "", |ui, _| {
        ui.add(TextField::new(name.as_str(), &mut edited.to.name).width(FIELD).max_length(80));
    });
    let command = here.say(COMMAND);
    let note = if edited.is_refused { here.say("Nothing can start with this command.") } else { String::new() };
    row(ui, here, &command, &note, |ui, _| {
        ui.add(TextField::new(command.as_str(), &mut edited.to.line).width(FIELD));
    });
    let shown = here.say(SHOWN);
    row(ui, here, &shown, "", |ui, _| {
        if let Some(is) = toggle(ui, &shown, edited.to.is_shown) {
            edited.to.is_shown = is;
        }
    });
    if let Some(to) = to {
        let languages = here.desktop.words.language().names();
        let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
        match program.change(&Folders::of_session(), &languages, &to) {
            Ok(()) => is_open = false,
            Err(error) => {
                complain!("plumora-settings: {} stays as it was: {error}", program.id);
                edited.is_refused = true;
            }
        }
    }
    if is_open {
        here.computer.entries.edited = Some(edited);
    }
}
