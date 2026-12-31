//! Devices without a cable.

use alovira::{Banner, ResponseExt, TextField, Ui, Widgets};
use plumora_look::link::{Act, BlueDevice, BlueWhy, Bluetooth, BluetoothAct, Question};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::phones;
use crate::rows::{BETWEEN, card, missing, percent, press, row, toggle};

const RADIO: &str = to_say("Bluetooth");
const OWN: &str = to_say("Your devices");
const NEAR: &str = to_say("Devices nearby");

pub const FINDS: &[&str] = &[RADIO, OWN, NEAR, to_say("Headphones"), phones::HEADING];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    radio(ui, here);
    ui.space(BETWEEN);
    phones::draw(ui, here);
}

fn radio(ui: &mut Ui, here: &mut Here) {
    let bluetooth = here.computer.bluetooth.clone().unwrap_or_default();
    let Some(is_on) = bluetooth.is_on else {
        let why = if bluetooth.is_there {
            to_say("This computer has no Bluetooth.")
        } else {
            to_say("No service looks after Bluetooth. It needs BlueZ.")
        };
        let text = here.say(why);
        return missing(ui, here, &text);
    };
    card(ui, here, |ui, here| {
        let name = here.say(RADIO);
        row(ui, here, &name, "", |ui, here| {
            if let Some(is) = toggle(ui, &name, is_on) {
                act(here, BluetoothAct::Radio(is));
            }
        });
    });
    if let Some(failed) = bluetooth.failed {
        let why = here.say(why(failed));
        ui.add(Banner::warning(why.as_str()));
        ui.space(6.0);
    }
    if !is_on {
        return;
    }
    let (known, new): (Vec<_>, Vec<_>) = bluetooth.devices.iter().partition(|device| device.is_known);
    for (heading, devices) in [(OWN, known), (NEAR, new)] {
        if !devices.is_empty() {
            let heading = here.say(heading);
            here.heading(ui, &heading);
            card(ui, here, |ui, here| {
                for device in devices {
                    ui.keyed(&device.id, |ui| one(ui, here, &bluetooth, device));
                }
            });
        }
    }
    let search = here.say(if bluetooth.searches { "Stop searching" } else { "Search for devices" });
    if press(ui, here, &search) {
        act(here, BluetoothAct::Search(!bluetooth.searches));
    }
    let text = here.say("Put the device into the mode in which it can be found.");
    here.note(ui, &text);
}

fn act(here: &mut Here, does: BluetoothAct) {
    here.act(Act::Bluetooth(does));
}

fn one(ui: &mut Ui, here: &mut Here, bluetooth: &Bluetooth, device: &BlueDevice) {
    let begins = bluetooth.begins.as_ref() == Some(&device.id);
    let note = match (begins, device.is_on, device.level) {
        (true, ..) => here.say("Connecting"),
        (_, true, Some(level)) => here.fill("Connected, battery {level}", &[("level", &percent(level.into(), 100))]),
        (_, true, None) => here.say("Connected"),
        _ => String::new(),
    };
    row(ui, here, &device.name, &note, |ui, here| {
        if device.is_known {
            let tip = here.say("Forget this device");
            if ui.icon_button(alovira::Icon::Trash).tooltip(ui, &tip).clicked {
                act(here, BluetoothAct::Forget(device.id.clone()));
            }
        }
        let name = here.say(if device.is_on { "Disconnect" } else { "Connect" });
        ui.enabled(bluetooth.begins.is_none(), |ui| {
            if ui.button(&*name).clicked {
                let id = device.id.clone();
                here.computer.answer.clear();
                act(here, if device.is_on { BluetoothAct::Leave(id) } else { BluetoothAct::Join(id) });
            }
        });
    });
    if let Some(question) = bluetooth.asks.as_ref().filter(|_| begins) {
        answer(ui, here, question);
    }
}

fn answer(ui: &mut Ui, here: &mut Here, question: &Question) {
    let (name, note) = match question {
        Question::Same(number) => {
            (here.fill("Does the device show the number {number}?", &[("number", number)]), String::new())
        }
        Question::Type(number) => {
            (here.fill("Type {number} on the device, and then Enter.", &[("number", number)]), String::new())
        }
        Question::Tell => (here.say("Type the code of the device"), here.say("It is often 0000 or 1234.")),
    };
    row(ui, here, &name, &note, |ui, here| {
        let mut said = None;
        match question {
            Question::Same(_) => {
                let (yes, no) = (here.say("Yes"), here.say("No"));
                if ui.prominent_button(&*yes).clicked {
                    said = Some(Some(String::new()));
                }
                if ui.button(&*no).clicked {
                    said = Some(None);
                }
            }
            Question::Type(_) | Question::Tell => {
                if *question == Question::Tell {
                    let field = ui.add(TextField::new(name.as_str(), &mut here.computer.answer).width(120.0));
                    let join = here.say("Connect");
                    let is_sent = field.submitted(ui) || ui.prominent_button(&*join).clicked;
                    if is_sent && !here.computer.answer.is_empty() {
                        said = Some(Some(std::mem::take(&mut here.computer.answer)));
                    }
                }
                let cancel = here.say("Cancel");
                if ui.button(&*cancel).clicked {
                    said = Some(None);
                }
            }
        }
        if let Some(said) = said {
            act(here, BluetoothAct::Answer(said));
        }
    });
}

fn why(failed: BlueWhy) -> &'static str {
    match failed {
        BlueWhy::Refused => to_say("The device did not agree."),
        BlueWhy::Away => to_say("The device does not answer. It may be off or too far away."),
        BlueWhy::Blocked => to_say("A switch or the airplane mode keeps Bluetooth off."),
        BlueWhy::Other => to_say("Bluetooth did not do it."),
    }
}
