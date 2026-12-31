//! Which devices on Thunderbolt may reach the computer, on the page about privacy.

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{BETWEEN, card, failed, row};
use crate::service::{Service, change_on_bus, read_on_bus};
use crate::thunder::{allow, forget, read};

pub const HEADING: &str = to_say("Thunderbolt and USB4");

/// Nothing where there is no such socket.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.thunder.get_or_insert_with(|| Service::new(|| read_on_bus(read))).look(ui);
    let Some(Some(things)) = told.is else { return };
    let heading = here.say(HEADING);
    here.heading(ui, &heading);
    failed(ui, here, told.why.as_ref());
    if things.is_empty() {
        let note = here.say("Nothing is connected.");
        here.note(ui, &note);
        return ui.space(BETWEEN);
    }
    card(ui, here, |ui, here| {
        for thing in &things {
            let note = here.say(match (thing.is_there, thing.may) {
                (true, true) => to_say("Connected"),
                (true, false) => to_say("Waits until you allow it"),
                (false, _) => to_say("Not connected now"),
            });
            ui.keyed(&thing.id, |ui| {
                row(ui, here, &thing.name, &note, |ui, here| {
                    let id = thing.id.clone();
                    let Some(service) = &here.computer.thunder else { return };
                    if thing.is_kept && ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Forget this device")).clicked
                    {
                        service.change(move || change_on_bus(|connection| forget(connection, &id)));
                    } else if !thing.is_kept && thing.is_there && ui.button(&*here.say("Allow always")).clicked {
                        service.change(move || change_on_bus(|connection| allow(connection, &id)));
                    }
                });
            });
        }
    });
    let note = here.say("Such a device can reach the memory of the computer. Only allow those that you know.");
    here.note(ui, &note);
    ui.space(BETWEEN);
}
