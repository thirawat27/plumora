//! How the program for files shows a folder. The same choices are in its own menu.

use alovira::Ui;
use plumora_look::settings::{FILES_HIDDEN, FILES_LIST, FILES_ORDER, FILES_PREVIEW, FILES_TURNED};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, choice, switch};

pub const TITLE: &str = to_say("How folders look");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    // Another program for files has settings of its own.
    if here.desktop.programs.called("plumora-files").is_none() {
        return;
    }
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let names = [to_say("Name"), to_say("Last change"), to_say("Size"), to_say("Kind")];
        choice(ui, here, to_say("Sort by"), &FILES_ORDER, &names);
        switch(ui, here, to_say("The other way round"), "", &FILES_TURNED);
        switch(ui, here, to_say("As a list"), "", &FILES_LIST);
        switch(ui, here, to_say("Hidden files"), "", &FILES_HIDDEN);
        let when = to_say("In a window that is wide enough and has only one side.");
        switch(ui, here, to_say("Preview beside the files"), when, &FILES_PREVIEW);
    });
}
