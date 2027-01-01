//! The printers, and what waits for them.

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::shares;
use crate::printers::{Printer, Printers, Stand, add, cancel, go_on, place_of, read, remove, set_usual};
use crate::rows::{card, failed, missing, one_of_said, press, press_one, row};
use crate::service::{Service, Why};

const USUAL: &str = to_say("Print on");
const ADD: &str = to_say("Add a printer");
const WAITING: &str = to_say("Waiting to be printed");
const FIELD: f32 = 220.0;

pub const FINDS: &[&str] = &[USUAL, ADD, shares::ADD, WAITING, to_say("Printer")];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.printers.get_or_insert_with(|| Service::new(read)).look(ui);
    failed(ui, here, told.why.as_ref());
    let Some(printers) = &told.is else {
        let text = here.say("There is nothing to print with. It needs CUPS, and its service has to run.");
        return missing(ui, here, &text);
    };
    if printers.all.is_empty() {
        let text = here.say("There is no printer. Those in the network come by themselves when they are on.");
        missing(ui, here, &text);
    } else {
        usual(ui, here, printers);
        card(ui, here, |ui, here| {
            for printer in &printers.all {
                ui.keyed(&printer.id, |ui| one(ui, here, printer));
            }
        });
    }
    if !printers.jobs.is_empty() {
        let heading = here.say(WAITING);
        here.heading(ui, &heading);
        card(ui, here, |ui, here| {
            for job in &printers.jobs {
                row(ui, here, &job.id, "", |ui, here| {
                    if ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Do not print it")).clicked {
                        let id = job.id.clone();
                        change(here, move || cancel(&id));
                    }
                });
            }
        });
    }
    if here.computer.new_printer.is_none() && here.computer.new_share.is_none() {
        let names = [here.say(ADD), here.say(shares::ADD)];
        match press_one(ui, here, &[&names[0], &names[1]]) {
            Some(0) => here.computer.new_printer = Some(Default::default()),
            Some(_) => here.computer.new_share = Some(Default::default()),
            None => {}
        }
        return;
    }
    new_one(ui, here);
    shares::draw(ui, here);
}

fn change(here: &Here, job: impl FnOnce() -> Result<(), Why> + Send + 'static) {
    if let Some(service) = &here.computer.printers {
        service.change(job);
    }
}

fn usual(ui: &mut Ui, here: &mut Here, printers: &Printers) {
    card(ui, here, |ui, here| {
        let name = here.say(USUAL);
        let note = here.say("If a program does not ask");
        let names: Vec<String> = printers.all.iter().map(|printer| printer.name.clone()).collect();
        let mut place = printers.all.iter().position(|printer| printer.is_usual).unwrap_or(usize::MAX);
        row(ui, here, &name, &note, |ui, here| {
            if one_of_said(ui, &name, &mut place, &names) {
                let id = printers.all[place].id.clone();
                change(here, move || set_usual(&id));
            }
        });
    });
}

fn one(ui: &mut Ui, here: &mut Here, printer: &Printer) {
    let note = here.say(match printer.stand {
        Stand::Waits => to_say("Ready"),
        Stand::Prints => to_say("Prints now"),
        Stand::Stopped => to_say("Stopped"),
    });
    row(ui, here, &printer.name, &note, |ui, here| {
        let id = printer.id.clone();
        if printer.stand == Stand::Stopped && ui.button(&*here.say("Go on")).clicked {
            let id = id.clone();
            change(here, move || go_on(&id));
        }
        if printer.is_kept && ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Remove")).clicked {
            change(here, move || remove(&id));
        }
    });
}

fn new_one(ui: &mut Ui, here: &mut Here) {
    let Some([mut name, mut address]) = here.computer.new_printer.take() else {
        let title = here.say(ADD);
        if press(ui, here, &title) {
            here.computer.new_printer = Some(Default::default());
        }
        return;
    };
    let heading = here.say(ADD);
    here.heading(ui, &heading);
    let is_good = !name.trim().is_empty() && place_of(&address).is_some();
    let mut wanted = None;
    card(ui, here, |ui, here| {
        let title = here.say("Name");
        row(ui, here, &title, "", |ui, _| {
            ui.add(TextField::new(title.as_str(), &mut name).width(FIELD).max_length(80));
        });
        let title = here.say("Address");
        let note = here.say("Its name or number in the network, such as 192.168.1.9");
        row(ui, here, &title, &note, |ui, _| {
            let field = ui.add(TextField::new(title.as_str(), &mut address).width(FIELD).max_length(300));
            wanted = field.submitted(ui).then_some(true);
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
        Some(true) if is_good => change(here, move || add(name.trim(), &address)),
        _ => here.computer.new_printer = Some([name, address]),
    }
}
