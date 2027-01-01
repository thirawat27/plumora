//! The programs that start with the login.

use alovira::{Icon, ResponseExt, Ui, Widgets};
use plumora_base::complain;
use plumora_look::programs::{Folders, add_startup, startup};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, one_of_said, row, toggle};

const TITLE: &str = to_say("Programs at the login");
const ADD: &str = to_say("Add a program");

pub const FINDS: &[&str] = &[TITLE, ADD, to_say("Autostart")];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let folders = Folders::of_session();
    let languages = here.desktop.words.language().names();
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    let now = ui.ctx.time();
    // Other programs put themselves here too.
    let is_old = here.computer.startup.as_ref().is_none_or(|(read, _)| now - read > 1.0);
    if is_old {
        here.computer.startup = Some((now, startup(&folders, &languages)));
    }
    let all = here.computer.startup.as_ref().map(|(_, all)| all.clone()).unwrap_or_default();
    let mut done = Ok(());
    let mut is_new = false;
    card(ui, here, |ui, here| {
        for one in &all {
            let from = if one.is_own { String::new() } else { here.say("Comes with the system") };
            let note = [from, measured(here, &one.program.id)];
            let note = note.into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" · ");
            ui.keyed(&one.program.id, |ui| {
                row(ui, here, &one.program.name, &note, |ui, here| {
                    let tip = here.say("Remove");
                    if one.is_own && ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
                        (done, is_new) = (one.remove(), true);
                    }
                    if let Some(is) = toggle(ui, &one.program.name, one.is_on) {
                        (done, is_new) = (one.set(&folders, is), true);
                    }
                });
            });
        }
        let name = here.say(ADD);
        row(ui, here, &name, "", |ui, here| {
            let is_free = |id: &str| all.iter().all(|one| one.program.id != id);
            let mut programs: Vec<_> =
                here.desktop.programs.all().iter().filter(|it| it.is_for_people && is_free(&it.id)).collect();
            programs.sort_by_key(|program| program.name.to_lowercase());
            let names: Vec<String> = programs.iter().map(|program| program.name.clone()).collect();
            let mut place = usize::MAX;
            if one_of_said(ui, &name, &mut place, &names)
                && let Some(program) = programs.get(place)
            {
                (done, is_new) = (add_startup(&folders, program), true);
            }
        });
    });
    if is_new {
        here.computer.startup = None;
    }
    if let Err(error) = done {
        complain!("plumora-settings: the programs of the login stay as they were: {error}");
    }
}

/// How long it took at this login.
fn measured(here: &Here, id: &str) -> String {
    let spent = &here.computer.spent;
    let Some(begun) = spent.begun.iter().find(|begun| begun.program == id) else { return String::new() };
    let seconds =
        |thousandths: u64| here.fill("{seconds} s", &[("seconds", &format!("{:.1}", thousandths as f64 / 1e3))]);
    let processor = seconds(begun.processor);
    match begun.window {
        Some(window) => here.fill(
            "Window after {time}, {processor} of the processor",
            &[("time", &seconds(window)), ("processor", &processor)],
        ),
        None => here.fill("{processor} of the processor, no window", &[("processor", &processor)]),
    }
}
