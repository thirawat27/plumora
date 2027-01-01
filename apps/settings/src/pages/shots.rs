//! Where pictures of the screen go, below the keys that take them.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::settings::{Kind, SHOT_COPY, SHOT_FOLDER, SHOT_POINTER};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, row, switch};

const SHOTS: &str = to_say("Pictures of the screen");
pub const FOLDER: &str = to_say("Folder for pictures of the screen");
pub const POINTER: &str = to_say("The pointer is in pictures of the screen");
pub const COPY: &str = to_say("Saved ones can be pasted, too");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(SHOTS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let name = here.say(FOLDER);
        let note = here.say("In your pictures, or a whole path such as ~/Shots");
        row(ui, here, &name, &note, |ui, here| {
            let now = here.desktop.settings.get(&SHOT_FOLDER);
            let is_usual = now == SHOT_FOLDER.kind.usual();
            // The usual one is called as the language says it.
            let now = if is_usual { here.say("Screenshots") } else { now };
            let back = here.say("Back to the usual");
            if !is_usual && ui.icon_button(Icon::Undo).tooltip(ui, &back).clicked {
                here.set_text(&SHOT_FOLDER, "usual");
            }
            let id = ui.name("folder");
            let mut typed: Option<String> = ui.ctx.get(id);
            let mut text = typed.clone().unwrap_or_else(|| now.clone());
            let field = ui.add(TextField::new(name.as_str(), &mut text).width(200.0).max_length(500));
            if field.changed {
                typed = Some(text.clone());
            }
            let is_done = field.submitted(ui) || !field.focused;
            if is_done
                && let Some(typed) = typed.take()
                && !typed.trim().is_empty()
                && typed != now
            {
                here.set_text(&SHOT_FOLDER, typed.trim());
            }
            ui.ctx.set(id, typed);
        });
        switch(ui, here, POINTER, "", &SHOT_POINTER);
        switch(ui, here, COPY, "", &SHOT_COPY);
    });
}
