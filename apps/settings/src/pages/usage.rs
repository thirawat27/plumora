//! How long somebody has used the screen today, and with what.

use alovira::{Progress, Ui};
use plumora_look::settings::{USAGE_BREAK, USAGE_COUNT};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{amount, card, missing, number, row, switch};

pub const TITLE: &str = to_say("Screen time");
pub const BREAK: &str = to_say("Remind of a break after");
/// So many programs are shown.
const MOST: usize = 8;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    let minutes = format!(" {}", here.say("min"));
    card(ui, here, |ui, here| {
        switch(
            ui,
            here,
            TITLE,
            to_say("Counts how long you use the screen today. It never leaves this computer"),
            &USAGE_COUNT,
        );
        number(ui, here, BREAK, to_say("Five minutes away are a break. 0 is never"), &USAGE_BREAK, &minutes);
    });
    if !here.desktop.settings.get(&USAGE_COUNT) {
        return;
    }
    let Some(usage) = here.computer.usage.clone() else {
        let text = here.say("Nothing is counted. This window manager does not say whether somebody is there.");
        return missing(ui, here, &text);
    };
    card(ui, here, |ui, here| {
        let (name, whole) = (here.say("Today"), long(here, usage.whole));
        row(ui, here, &name, "", |ui, _| amount(ui, &whole));
        for (id, seconds) in usage.programs.iter().filter(|(_, seconds)| *seconds >= 60).take(MOST) {
            let known = here.desktop.programs.called(id).map_or_else(|| id.clone(), |program| program.name.clone());
            let time = long(here, *seconds);
            ui.keyed(id, |ui| {
                row(ui, here, &known, "", |ui, _| {
                    let part = *seconds as f32 / usage.whole.max(1) as f32;
                    ui.add(Progress::new(known.as_str(), part.min(1.0)).width(160.0));
                    amount(ui, &time);
                });
            });
        }
    });
}

fn long(here: &Here, seconds: u32) -> String {
    let (hours, minutes) = ((seconds / 3600).to_string(), (seconds / 60 % 60).to_string());
    if seconds < 3600 {
        return here.fill("{minutes} min", &[("minutes", &minutes)]);
    }
    here.fill("{hours} h {minutes} min", &[("hours", &hours), ("minutes", &minutes)])
}
