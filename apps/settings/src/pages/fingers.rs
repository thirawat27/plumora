//! The fingers that open this computer, on the page with the people.

use std::time::Duration;

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::words::to_say;

use crate::fingers::{FINGERS, Fingers, Learning, Step, forget_finger, read};
use crate::here::Here;
use crate::rows::{card, failed, one_of, row};
use crate::service::{Service, Why, change_on_bus, read_on_bus};

pub const HEADING: &str = to_say("Fingerprints");
const SOON: Duration = Duration::from_millis(100);

/// Nothing where there is no reader.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    let told = here.computer.fingers.get_or_insert_with(|| Service::new(|| read_on_bus(read))).look(ui);
    let Some(Some(fingers)) = &told.is else { return };
    let heading = here.say(HEADING);
    here.heading(ui, &heading);
    failed(ui, here, told.why.as_ref());
    card(ui, here, |ui, here| {
        for finger in &fingers.known {
            let name = here.say(FINGERS[*finger].1);
            row(ui, here, &name, "", |ui, here| {
                if ui.icon_button(Icon::Trash).tooltip(ui, &here.say("Remove")).clicked {
                    let (reader, finger) = (fingers.reader.clone(), *finger);
                    change(here, move |connection| forget_finger(connection, &reader, finger));
                }
            });
        }
        if here.computer.learning.is_some() { learning(ui, here, fingers) } else { choose(ui, here, fingers) }
    });
    let note = here.say("They also open the locked screens and the login, where the system is set up for that.");
    here.note(ui, &note);
    ui.space(crate::rows::BETWEEN);
}

fn change(here: &Here, job: impl FnOnce(&zbus::Connection) -> zbus::Result<()> + Send + 'static) {
    if let Some(service) = &here.computer.fingers {
        service.change(|| change_on_bus(job));
    }
}

fn choose(ui: &mut Ui, here: &mut Here, fingers: &Fingers) {
    let free: Vec<usize> = (0..FINGERS.len()).filter(|finger| !fingers.known.contains(finger)).collect();
    if free.is_empty() {
        return;
    }
    let name = here.say("Add a finger");
    row(ui, here, &name, "", |ui, here| {
        let names: Vec<_> = free.iter().map(|finger| FINGERS[*finger].1).collect();
        let mut place = free.iter().position(|finger| *finger == here.computer.finger).unwrap_or_default();
        one_of(ui, here, &name, &mut place, &names);
        here.computer.finger = free[place];
        if ui.button(&*here.say("Add")).clicked {
            here.computer.learning = Some(Learning::begin(fingers.reader.clone(), free[place]));
        }
    });
}

fn learning(ui: &mut Ui, here: &mut Here, fingers: &Fingers) {
    let Some((step, finger)) = here.computer.learning.as_ref().map(|it| (it.step(), it.finger)) else { return };
    let mut is_over = false;
    let note = match step {
        Step::Begins => here.say("One moment…"),
        Step::Shows(seen, again) => {
            let wanted = if fingers.is_drawn {
                "Draw the finger over the reader, again and again"
            } else {
                "Lay the finger on the reader and lift it, again and again"
            };
            let note = here.say(again.unwrap_or(wanted));
            let (seen, times) = (seen.to_string(), fingers.times.to_string());
            if fingers.times > 0 {
                here.fill("{note} ({seen} of {times})", &[("note", &note), ("seen", &seen), ("times", &times)])
            } else {
                note
            }
        }
        Step::Done => {
            is_over = true;
            // Reads them again.
            change(here, |_| Ok(()));
            String::new()
        }
        Step::Failed(why) => {
            is_over = true;
            let why = if let Why::Other(text) = why { Why::Other(here.say(&text)) } else { why };
            if let Some(service) = &here.computer.fingers {
                service.change(move || Err(why));
            }
            String::new()
        }
    };
    let name = here.say(FINGERS[finger].1);
    row(ui, here, &name, &note, |ui, here| is_over |= ui.button(&*here.say("Cancel")).clicked);
    if is_over {
        here.computer.learning = None;
    }
    ui.ctx.request_repaint_after(SOON);
}
