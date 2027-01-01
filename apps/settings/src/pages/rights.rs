//! Which programs use the camera and the microphones now, what programs in a box may do, and which of them go on without
//! a window. On the page about privacy.

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rights::{Right, What, allow, end, forget, read};
use crate::rows::{BETWEEN, card, failed, row, toggle};
use crate::service::Service;

pub const NOW: &str = to_say("In use now");
pub const RIGHTS: &str = to_say("What programs may do");
pub const BEHIND: &str = to_say("Programs in the background");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    now(ui, here);
    let told = here.computer.rights.get_or_insert_with(|| Service::new(read)).look(ui);
    let heading = here.say(RIGHTS);
    here.heading(ui, &heading);
    failed(ui, here, told.why.as_ref().filter(|_| told.is.is_some()));
    let rights = told.is.unwrap_or_default();
    if !rights.all.is_empty() {
        card(ui, here, |ui, here| {
            for right in &rights.all {
                ui.keyed((&right.program, right.what as u8), |ui| one(ui, here, right));
            }
        });
    }
    let note = here.say(if rights.all.is_empty() {
        to_say("No program has asked yet. Those of Flatpak ask before they use the camera or see the screen.")
    } else {
        to_say("This is for programs that run in a box, such as those of Flatpak. Others can use all of it unasked.")
    });
    here.note(ui, &note);
    ui.space(BETWEEN);
    if rights.behind.is_empty() {
        return;
    }
    let heading = here.say(BEHIND);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        for program in rights.behind {
            let name = name_of(here, &program.program);
            ui.keyed(&program.program, |ui| {
                row(ui, here, &name, &program.does, |ui, here| {
                    if ui.button(&*here.say("End")).clicked
                        && let Some(service) = &here.computer.rights
                    {
                        let id = program.program.clone();
                        service.change(move || end(&id));
                    }
                });
            });
        }
    });
    ui.space(BETWEEN);
}

/// By all programs, also those without a box.
fn now(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(NOW);
    here.heading(ui, &heading);
    let all = [
        (to_say("Camera"), here.computer.camera.clone()),
        (to_say("Microphone"), here.computer.sound.as_ref().map(|sound| sound.listeners.clone()).unwrap_or_default()),
    ];
    card(ui, here, |ui, here| {
        for (name, programs) in all {
            let named = programs
                .iter()
                .map(|program| if program.is_empty() { here.say("A program without a name") } else { program.clone() });
            let by = named.collect::<Vec<_>>().join(", ");
            let (name, by) = (here.say(name), if by.is_empty() { here.say("Nobody uses it") } else { by });
            row(ui, here, &name, &by, |_, _| ());
        }
    });
}

fn one(ui: &mut Ui, here: &mut Here, right: &Right) {
    let name = name_of(here, &right.program);
    let what = here.say(match right.what {
        What::Camera => to_say("Camera"),
        What::Microphone => to_say("Microphone"),
        What::Place => to_say("Where you are"),
        What::Screenshot => to_say("Pictures of the screen"),
        What::Background => to_say("Go on without a window"),
        What::Notices => to_say("Notifications"),
    });
    row(ui, here, &name, &what, |ui, here| {
        let Some(service) = &here.computer.rights else { return };
        if ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Let it ask again")).clicked {
            let right = right.clone();
            service.change(move || forget(&right));
        }
        if let Some(may) = toggle(ui, &format!("{name}, {what}"), right.may) {
            let right = right.clone();
            service.change(move || allow(&right, may));
        }
    });
}

fn name_of(here: &Here, id: &str) -> String {
    here.desktop.programs.called(id).map_or_else(|| id.to_string(), |program| program.name.clone())
}
