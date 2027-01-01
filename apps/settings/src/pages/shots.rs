//! Where pictures and videos of the screen go, below the keys that make them.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::settings::{
    Kind, SHOT_COPY, SHOT_FOLDER, SHOT_POINTER, Setting, Text, VIDEO_FOLDER, VIDEO_MICROPHONE, VIDEO_POINTER,
    VIDEO_SOUND,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, row, switch};

const SHOTS: &str = to_say("Pictures of the screen");
pub const FOLDER: &str = to_say("Folder for pictures of the screen");
pub const POINTER: &str = to_say("The pointer is in pictures of the screen");
pub const COPY: &str = to_say("Saved ones can be pasted, too");
const VIDEOS: &str = to_say("Videos of the screen");
pub const VIDEOS_FOLDER: &str = to_say("Folder for videos of the screen");
pub const SOUND: &str = to_say("Videos have what the computer plays in them");
pub const MICROPHONE: &str = to_say("Videos have the microphone in them");
pub const IN_VIDEOS: &str = to_say("The pointer is in videos of the screen");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(SHOTS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let note = to_say("In your pictures, or a whole path such as ~/Shots");
        folder(ui, here, (FOLDER, note), (&SHOT_FOLDER, to_say("Screenshots")));
        switch(ui, here, POINTER, "", &SHOT_POINTER);
        switch(ui, here, COPY, "", &SHOT_COPY);
    });
    let heading = here.say(VIDEOS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let note = to_say("In your videos, or a whole path such as ~/Films");
        folder(ui, here, (VIDEOS_FOLDER, note), (&VIDEO_FOLDER, to_say("Screen recordings")));
        switch(ui, here, SOUND, to_say("You can also choose it for each of them"), &VIDEO_SOUND);
        switch(ui, here, MICROPHONE, "", &VIDEO_MICROPHONE);
        switch(ui, here, IN_VIDEOS, "", &VIDEO_POINTER);
    });
}

/// `usual` is how the language calls the usual one.
fn folder(ui: &mut Ui, here: &mut Here, (name, note): (&str, &str), (setting, usual): (&Setting<Text>, &str)) {
    let name = here.say(name);
    let note = here.say(note);
    row(ui, here, &name, &note, |ui, here| {
        let now = here.desktop.settings.get(setting);
        let is_usual = now == setting.kind.usual();
        // The usual one is called as the language says it.
        let now = if is_usual { here.say(usual) } else { now };
        let back = here.say("Back to the usual");
        if !is_usual && ui.icon_button(Icon::Undo).tooltip(ui, &back).clicked {
            here.set_text(setting, "usual");
        }
        let id = ui.name(setting.name);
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
            here.set_text(setting, typed.trim());
        }
        ui.ctx.set(id, typed);
    });
}
