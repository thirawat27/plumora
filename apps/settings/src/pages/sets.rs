//! The programs that are opened together, and the sets of work. They are made where their windows are: in the overview,
//! and on the panel with all sets.

use std::time::Duration;

use alovira::{Icon, Ui, Widgets};
use plumora_look::link::{Act, WorkAct};
use plumora_look::settings::{Kind, PROGRAM_SETS};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, sign, thing};

pub const TITLE: &str = to_say("Sets of programs");
pub const WORK: &str = to_say("Sets of work");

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
            let mut about: Vec<String> = set.programs.iter().map(name).collect();
            if let Some(work) = &set.work {
                about.extend(work.wallpaper.is_some().then(|| here.say("Wallpaper")));
                about.extend(work.quiet.unwrap_or_default().then(|| here.say("Do not disturb")));
            }
            let about = about.join(" · ");
            ui.keyed(&set.name, |ui| {
                thing(ui, here, &set.name, &about, |ui, here| {
                    let name = here.say("Switch to it");
                    if set.work.is_some() && ui.button(&*name).clicked {
                        here.act(Act::Work(WorkAct::Switch(set.name.clone())));
                    }
                    let tip = here.say("Forget this set");
                    if sign(ui, Icon::Trash, &tip) {
                        sets.retain(|one| one.name != set.name);
                    }
                });
            });
        }
        let name = here.say(WORK);
        let note = here.say("Programs with their workspaces, the wallpaper and do not disturb, in one step.");
        thing(ui, here, &name, &note, |ui, here| {
            let name = here.say("Choose or keep…");
            if ui.button(&*name).clicked {
                here.act(Act::Work(WorkAct::Choose));
            }
        });
    });
    if sets != before {
        here.set_written(PROGRAM_SETS.name, PROGRAM_SETS.kind.write(&sets).to_string());
        // The daemon may have to say it first.
        ui.ctx.request_repaint_after(Duration::from_millis(100));
    }
}
