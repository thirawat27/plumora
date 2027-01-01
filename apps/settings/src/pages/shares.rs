//! A form for a printer that a computer with Windows shares.

use alovira::{ResponseExt, TextField, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, missing, one_of, press, row, toggle};
use crate::shares::{Share, Speaks, add, is_good, is_ready};

pub const ADD: &str = to_say("Add a printer that Windows shares");
const FIELD: f32 = 220.0;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let Some((mut name, mut share)) = here.computer.new_share.take() else {
        let title = here.say(ADD);
        if press(ui, here, &title) {
            here.computer.new_share = Some(Default::default());
        }
        return;
    };
    let heading = here.say(ADD);
    here.heading(ui, &heading);
    if !is_ready() {
        let text = here.say("This needs Samba. Install the package “smbclient” or “samba-client”, and come back.");
        missing(ui, here, &text);
        let title = here.say("Cancel");
        if !press(ui, here, &title) {
            here.computer.new_share = Some((name, share));
        }
        return;
    }
    let mut wanted = None;
    card(ui, here, |ui, here| {
        let title = here.say("Name");
        row(ui, here, &title, "", |ui, _| {
            ui.add(TextField::new(title.as_str(), &mut name).width(FIELD).max_length(80));
        });
        let title = here.say("Computer");
        let note = here.say("Its name or number in the network, such as 192.168.1.9");
        row(ui, here, &title, &note, |ui, _| {
            ui.add(TextField::new(title.as_str(), &mut share.computer).width(FIELD).max_length(300));
        });
        let title = here.say("Printer");
        let note = here.say("The name under which Windows shares it");
        row(ui, here, &title, &note, |ui, _| {
            let field = ui.add(TextField::new(title.as_str(), &mut share.printer).width(FIELD).max_length(80));
            wanted = field.submitted(ui).then_some(true);
        });
        speaks(ui, here, &mut share);
        let title = here.say("Windows asks who prints");
        let note = here.say("The name and the password are asked for when you print");
        row(ui, here, &title, &note, |ui, _| {
            share.asks = toggle(ui, &title, share.asks).unwrap_or(share.asks);
        });
        row(ui, here, "", "", |ui, here| {
            if ui.button(&*here.say("Cancel")).clicked {
                wanted = Some(false);
            }
            if ui.prominent_button(&*here.say("Add")).clicked {
                wanted = Some(true);
            }
        });
    });
    match wanted {
        Some(false) => {}
        Some(true) if !name.trim().is_empty() && is_good(&share) => {
            if let Some(service) = &here.computer.printers {
                service.change(move || add(name.trim(), &share));
            }
        }
        _ => here.computer.new_share = Some((name, share)),
    }
}

fn speaks(ui: &mut Ui, here: &mut Here, share: &mut Share) {
    const ALL: [Speaks; 2] = [Speaks::Pcl, Speaks::PostScript];
    let title = here.say("What it understands");
    let note = here.say("Most office printers know PCL");
    let mut place = ALL.iter().position(|one| *one == share.speaks).unwrap_or_default();
    row(ui, here, &title, &note, |ui, here| {
        if one_of(ui, here, &title, &mut place, &["PCL", "PostScript"]) {
            share.speaks = ALL[place];
        }
    });
}
