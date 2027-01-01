//! What the keys write, and how fast.

use std::path::Path;

use alovira::{Icon, ResponseExt, TextField, Ui, Widgets};
use plumora_look::settings::{CAPS, DELAY, KEEP_LAYOUT, LAYOUTS, NUMBERS, Named, REPEAT};
use plumora_look::words::to_say;

use crate::here::{Here, Layouts};
use crate::rows::{card, choice, number, one_of_said, row, switch};

const LANGUAGES: &str = to_say("Languages of the keyboard");
const ADD: &str = to_say("Add a language");
const OWN: &str = to_say("Each window keeps its own language");
const CAPS_LOCK: &str = to_say("Caps Lock is");
const FAST: &str = to_say("How fast a held key repeats");
const WAIT: &str = to_say("Wait before it repeats");
const NUMBER: &str = to_say("Numbers at the right side are on after the login");
const TRY: &str = to_say("Try it here");

pub const FINDS: &[&str] = &[LANGUAGES, ADD, OWN, CAPS_LOCK, FAST, WAIT, NUMBER, TRY];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(LANGUAGES);
    here.heading(ui, &heading);
    card(ui, here, layouts);
    here.part(ui, to_say("Special keys"));
    card(ui, here, |ui, here| {
        let is = [to_say("Caps Lock"), to_say("Escape"), to_say("Ctrl"), to_say("Nothing")];
        switch(ui, here, OWN, "", &KEEP_LAYOUT);
        choice(ui, here, CAPS_LOCK, &CAPS, &is);
        switch(ui, here, NUMBER, "", &NUMBERS);
    });
    here.part(ui, to_say("While a key is held"));
    card(ui, here, |ui, here| {
        number(ui, here, FAST, to_say("Times in a second"), &REPEAT, "");
        number(ui, here, WAIT, "", &DELAY, " ms");
        let name = here.say(TRY);
        let id = ui.name("try");
        let mut typed: String = ui.ctx.get(id);
        row(ui, here, &name, "", |ui, _| {
            ui.add(TextField::new(name.as_str(), &mut typed).width(230.0));
        });
        ui.ctx.set(id, typed);
    });
}

pub fn layouts(ui: &mut Ui, here: &mut Here) {
    let known = here.computer.layouts.get_or_insert_with(read).clone();
    let mut now = here.desktop.settings.get(&LAYOUTS);
    let before = now.clone();
    let mut gone = None;
    if now.is_empty() {
        let (name, note) = (here.say("That of the system"), here.say("Add one to choose for yourself"));
        row(ui, here, &name, &note, |_, _| ());
    }
    for (number, layout) in now.iter().enumerate() {
        let name = known.iter().find(|(id, _)| id == layout).map_or(layout, |(_, name)| name).clone();
        let note =
            if number == 0 && now.len() > 1 { here.say("Super+Space goes to the next one") } else { String::new() };
        ui.keyed(number, |ui| {
            row(ui, here, &name, &note, |ui, here| {
                if number > 0 {
                    let tip = here.say("Further up");
                    if ui.icon_button(Icon::ChevronUp).tooltip(ui, &tip).clicked {
                        gone = Some((number, true));
                    }
                }
                let tip = here.say("Remove");
                if ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
                    gone = Some((number, false));
                }
            });
        });
    }
    match gone {
        Some((number, true)) => now.swap(number, number - 1),
        Some((number, false)) => drop(now.remove(number)),
        None => {}
    }
    // XKB has no room for a fifth.
    if now.len() < 4 {
        let name = here.say(ADD);
        row(ui, here, &name, "", |ui, _| {
            let names: Vec<String> = known.iter().map(|(_, name)| name.clone()).collect();
            let mut place = usize::MAX;
            if one_of_said(ui, &name, &mut place, &names)
                && let Some((id, _)) = known.get(place)
                && !now.contains(id)
            {
                now.push(id.clone());
            }
        });
    }
    if now != before {
        here.set_written(LAYOUTS.name(), now.join(","));
    }
}

/// From the list that comes with XKB, wherever a distribution has it.
fn read() -> Layouts {
    let own = std::env::var("XKB_CONFIG_ROOT").ok();
    let folders = own.as_deref().into_iter().chain([
        "/usr/share/X11/xkb",
        "/usr/share/xkeyboard-config-2",
        "/run/current-system/sw/share/X11/xkb",
        "/usr/local/share/X11/xkb",
    ]);
    let text = folders
        .map(|folder| Path::new(folder).join("rules/evdev.lst"))
        .find_map(|file| std::fs::read_to_string(file).ok());
    let mut known = listed(&text.unwrap_or_default());
    if known.is_empty() {
        known = [("us", "English (US)"), ("th", "Thai"), ("ara", "Arabic")]
            .map(|(id, name)| (id.into(), name.into()))
            .into();
    }
    known.sort_by(|(_, one), (_, other)| one.cmp(other));
    known
}

fn listed(text: &str) -> Layouts {
    let mut known = Layouts::new();
    let mut part = "";
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("! ") {
            part = name.trim();
            continue;
        }
        let Some((id, about)) = line.trim().split_once(char::is_whitespace) else { continue };
        let about = about.trim();
        match part {
            // These stand for what is written elsewhere, and write nothing themselves.
            "layout" if id != "custom" => known.push((id.into(), about.into())),
            "variant" => {
                if let Some((layout, name)) = about.split_once(": ") {
                    known.push((format!("{layout}({id})"), name.into()));
                }
            }
            _ => {}
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn layouts_and_their_variants_are_read() {
        let text = "! model\n  pc101 Generic\n\n! layout\n  us              English (US)\n  custom  A user-defined one\n\n\
                    ! variant\n  dvorak          us: English (Dvorak)\n\n! option\n  grp   Switching\n";
        let known = listed(text);
        let wanted = [("us", "English (US)"), ("us(dvorak)", "English (Dvorak)")];
        assert_eq!(known, wanted.map(|(id, name)| (id.to_string(), name.to_string())));
    }
}
