//! The screen of the computer itself.

use alovira::Ui;
use plumora_look::link::Act;
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{amount, card, fact, missing, percent, row, slider};

const LIGHT: &str = to_say("Brightness");
const SCREENS: &str = to_say("Screens");

pub const FINDS: &[&str] = &[LIGHT, SCREENS];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    match here.computer.screen {
        Some(light) => card(ui, here, |ui, here| {
            let name = here.say(LIGHT);
            row(ui, here, &name, "", |ui, here| {
                // Nobody finds the way back from a screen that is black.
                let least = (light.most / 100).max(1);
                if let Some(now) = slider(ui, &name, light.now, least, light.most.max(least + 1)) {
                    if let Some(screen) = &mut here.computer.screen {
                        screen.now = now;
                    }
                    here.act(Act::Screen(now));
                }
                amount(ui, &percent(light.now, light.most));
            });
        }),
        None => {
            let text = here.say("The brightness of this screen cannot be changed from here.");
            missing(ui, here, &text);
        }
    }
    let heading = here.say(SCREENS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let screens: Vec<_> = here.desktop.screens.iter().map(|screen| (screen.name.clone(), screen.size)).collect();
        for (number, (name, size)) in screens.iter().enumerate() {
            let screen = here.fill("Screen {number}", &[("number", &(number + 1).to_string())]);
            let size = size.map(|(wide, high)| format!(" · {wide} × {high}")).unwrap_or_default();
            fact(ui, here, &screen, &format!("{name}{size}"));
        }
    });
}
