//! Phones and other computers, on the page of the devices without a cable.

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::phones::{Does, Pair, Phone, act, read};
use crate::rows::{card, failed, percent, row};
use crate::service::{Service, Why, change_on_session, read_on_session};

pub const HEADING: &str = to_say("Phones and other computers");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.phones.get_or_insert_with(|| Service::new(|| read_on_session(read))).look(ui);
    let heading = here.say(HEADING);
    here.heading(ui, &heading);
    let Some(phones) = told.is.filter(|phones| !phones.is_empty()) else {
        let note = match told.why {
            Some(Why::Missing) => to_say("They need KDE Connect, here and on the phone."),
            None | Some(_) => to_say("None is near. Open KDE Connect on the phone, in the same network."),
        };
        let note = here.say(note);
        return here.note(ui, &note);
    };
    failed(ui, here, told.why.as_ref());
    card(ui, here, |ui, here| {
        for phone in &phones {
            ui.keyed(&phone.id, |ui| one(ui, here, phone));
        }
    });
}

fn one(ui: &mut Ui, here: &mut Here, phone: &Phone) {
    let code = [("code", phone.code.as_str())];
    let note = match (phone.pair, phone.is_near, phone.battery) {
        (Pair::Asked, ..) => here.fill("Say yes there, if it shows {code}", &code),
        (Pair::Asks, ..) => here.fill("It wants to join. It has to show {code}", &code),
        (Pair::No, ..) => String::new(),
        (Pair::Yes, false, _) => here.say("Not near"),
        (Pair::Yes, true, Some(level)) => {
            here.fill("Connected, battery {level}", &[("level", &percent(level.into(), 100))])
        }
        (Pair::Yes, true, None) => here.say("Connected"),
    };
    row(ui, here, &phone.name, &note, |ui, here| {
        let mut does = None;
        match phone.pair {
            Pair::Yes => {
                if ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Forget this device")).clicked {
                    does = Some(Does::Leave(Pair::Yes));
                }
                if phone.can_ring && ui.button(&*here.say("Let it ring")).clicked {
                    does = Some(Does::Ring);
                }
            }
            Pair::No => {
                if ui.button(&*here.say("Connect")).clicked {
                    does = Some(Does::Join);
                }
            }
            Pair::Asked => {
                if ui.button(&*here.say("Cancel")).clicked {
                    does = Some(Does::Leave(Pair::Asked));
                }
            }
            Pair::Asks => {
                if ui.prominent_button(&*here.say("Yes")).clicked {
                    does = Some(Does::Accept);
                }
                if ui.button(&*here.say("No")).clicked {
                    does = Some(Does::Leave(Pair::Asks));
                }
            }
        }
        if let (Some(does), Some(service)) = (does, &here.computer.phones) {
            let id = phone.id.clone();
            service.change(move || change_on_session(|connection| act(connection, &id, does)));
        }
    });
}
