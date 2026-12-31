//! What fingers do that swipe over a touchpad.

use alovira::Ui;
use plumora_look::settings::{Choice, Does, Drags, SWIPES, Setting, TOUCHPAD_FINGERS};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, choice};

pub const THREE: &str = to_say("Swipes with three fingers");
pub const FOUR: &str = to_say("Swipes with four fingers");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    const WAYS: [&str; 4] = [to_say("To the left"), to_say("To the right"), to_say("Up"), to_say("Down")];
    let drags = here.desktop.settings.get(&TOUCHPAD_FINGERS);
    for (heading, (all, but)) in [THREE, FOUR].into_iter().zip(SWIPES.iter().zip([Drags::Three, Drags::Four])) {
        let said = here.say(heading);
        here.heading(ui, &said);
        if drags == but {
            let text = here.say("These fingers drag, so they do nothing else.");
            here.note(ui, &text);
            continue;
        }
        ui.keyed(heading, |ui| {
            card(ui, here, |ui, here| {
                for (way, setting) in WAYS.into_iter().zip(all) {
                    does(ui, here, way, setting);
                }
            });
        });
    }
}

/// What a swipe or a corner of the screen does.
pub fn does(ui: &mut Ui, here: &mut Here, name: &'static str, setting: &Setting<Choice<Does>>) {
    let one = |(_, does): &(&str, Does)| match does {
        Does::Nothing => to_say("Nothing"),
        Does::Desktop => to_say("Show the desktop"),
        Does::Next => to_say("Next workspace"),
        Does::Previous => to_say("Workspace before"),
        Does::Overview => to_say("Overview"),
        Does::Leave => to_say("Close the overview"),
        Does::Arrange => to_say("Windows side by side"),
        Does::Fill => to_say("Fill the screen or not"),
        Does::Start => to_say("Start menu"),
    };
    let names: Vec<&str> = setting.kind.0.iter().map(one).collect();
    choice(ui, here, name, setting, &names);
}
