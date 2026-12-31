//! The programs that are opened together. A set is made in the overview, where its windows are.

use std::time::Duration;

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_look::settings::{Kind, PROGRAM_SETS};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, row};

pub const TITLE: &str = to_say("Sets of programs");

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(TITLE);
    here.heading(ui, &heading);
    let before = here.desktop.settings.get(&PROGRAM_SETS);
    let mut sets = before.clone();
    card(ui, here, |ui, here| {
        if before.is_empty() {
            let text = here.say("Open what belongs together, press Super+Tab and keep it as a set.");
            ui.space(10.0);
            here.note(ui, &text);
            ui.space(10.0);
        }
        for set in &before {
            // One that is not installed any more has no other name.
            let name =
                |id: &String| here.desktop.programs.called(id).map_or(id.clone(), |program| program.name.clone());
            let about = set.programs.iter().map(name).collect::<Vec<_>>().join(" · ");
            ui.keyed(&set.name, |ui| {
                row(ui, here, &set.name, &about, |ui, here| {
                    let tip = here.say("Forget this set");
                    if ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
                        sets.retain(|one| one.name != set.name);
                    }
                });
            });
        }
    });
    if sets != before {
        here.set_written(PROGRAM_SETS.name, PROGRAM_SETS.kind.write(&sets).to_string());
        // The daemon may have to say it first.
        ui.ctx.request_repaint_after(Duration::from_millis(100));
    }
}
