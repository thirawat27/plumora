//! The security keys that open the locked screens, on the page with the people.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, failed, row};
use crate::service::Service;
use crate::tokens::{Tokens, add, read, remove};

pub const HEADING: &str = to_say("Security keys");
const PIN: &str = to_say("PIN of the key, if it has one");

/// Nothing as long as nobody has one.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.tokens.get_or_insert_with(|| Service::new(read)).look(ui);
    let Some(tokens) = told.is.filter(|tokens| tokens.is_there || tokens.count > 0) else { return };
    let heading = here.say(HEADING);
    here.heading(ui, &heading);
    failed(ui, here, told.why.as_ref());
    card(ui, here, |ui, here| {
        for place in 0..tokens.count {
            let name = here.fill("Security key {number}", &[("number", &(place + 1).to_string())]);
            row(ui, here, &name, "", |ui, here| {
                if ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Remove")).clicked {
                    change(here, move || remove(place));
                }
            });
        }
        another(ui, here, &tokens, told.is_busy);
    });
    let note = here.say(
        "Whoever touches one of them while it is plugged in opens the locked screens without the password, so take it with you.",
    );
    here.note(ui, &note);
    ui.space(crate::rows::BETWEEN);
}

fn change(here: &Here, job: impl FnOnce() -> Result<(), crate::service::Why> + Send + 'static) {
    if let Some(service) = &here.computer.tokens {
        service.change(job);
    }
}

fn another(ui: &mut Ui, here: &mut Here, tokens: &Tokens, is_busy: bool) {
    let name = here.say("Add a security key");
    let note = if !tokens.can {
        here.say("It needs pam_u2f and pamu2fcfg, which are not installed here")
    } else if is_busy {
        here.say("Touch the key as soon as it blinks")
    } else if tokens.is_there {
        String::new()
    } else {
        here.say("Plug it in first")
    };
    row(ui, here, &name, &note, |ui, here| {
        if !tokens.can || !tokens.is_there || is_busy {
            return;
        }
        let title = here.say(PIN);
        ui.add(TextField::new(title.as_str(), &mut here.computer.pin).password().width(220.0).max_length(63));
        if ui.button(&*here.say("Add")).clicked {
            let pin = std::mem::take(&mut here.computer.pin);
            change(here, move || add(pin));
        }
    });
}
