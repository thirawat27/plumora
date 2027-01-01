//! All settings as one file: it is written here, and on the other computer it shows what it would change.

use alovira::{Banner, TextField, Ui, Widgets};
use plumora_base::clean_to;
use plumora_look::settings::{Arrival, can_move_back, move_back};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::keys::shown;
use crate::moving::{Arriving, Moving, bring, place_of, save};
use crate::rows::{amount, card, row, toggle};

pub const HEADING: &str = to_say("To another computer");
pub const FILE: &str = to_say("What you have chosen as a file");
/// More letters of a value are no help.
const LONGEST: usize = 48;

pub fn draw(ui: &mut Ui, here: &mut Here) {
    here.part(ui, HEADING);
    let mut moving = here.computer.moving.take().unwrap_or_default();
    card(ui, here, |ui, here| file(ui, here, &mut moving));
    let note = "Look, keys, bars, sets and all else that you have chosen. Not in it: passwords, accounts, networks, \
                files, and what you have copied or used. The screens and the devices of a computer stay as they are.";
    here.note(ui, &here.say(note));
    if let Some(mut arriving) = moving.arriving.take() {
        match preview(ui, here, &mut arriving) {
            None => moving.arriving = Some(arriving),
            Some(false) => {}
            Some(true) => {
                let done = bring(&arriving);
                moving.can_go_back = can_move_back();
                moving.said = told(here, done, "It is all here now");
            }
        }
    }
    here.computer.moving = Some(moving);
}

fn told(here: &Here, done: Result<(), String>, good: &str) -> String {
    done.map_or_else(|why| here.fill("That did not work: {reason}", &[("reason", &why)]), |()| here.say(good))
}

fn file(ui: &mut Ui, here: &mut Here, moving: &mut Moving) {
    let note = if moving.said.is_empty() { here.say("To go on with them elsewhere") } else { moving.said.clone() };
    row(ui, here, &here.say(FILE), &note, |ui, here| {
        ui.add(TextField::new(here.say("Where the file is").as_str(), &mut moving.path).width(220.0));
        if ui.button(&*here.say("Save")).clicked {
            moving.said = match save(&moving.path) {
                Ok(left) if !left.is_empty() => {
                    here.fill("It is saved without this: {names}", &[("names", &left.join(", "))])
                }
                done => told(here, done.map(drop), "It is saved"),
            };
        }
        if ui.button(&*here.say("Open")).clicked {
            moving.said.clear();
            match Arrival::open(&place_of(&moving.path)) {
                Ok(arrival) => {
                    moving.arriving = Some(Arriving { arrival, with_commands: false, is_open: false });
                }
                Err(why) => moving.said = told(here, Err(why), ""),
            }
        }
    });
    if moving.can_go_back && moving.arriving.is_none() {
        row(ui, here, &here.say("Not what you wanted?"), "", |ui, here| {
            if ui.button(&*here.say("Back to what it was before")).clicked {
                let done = move_back();
                moving.can_go_back = can_move_back();
                moving.said = told(here, done, "It is as it was before");
            }
        });
    }
}

/// Says whether somebody wants it, once they have said so.
fn preview(ui: &mut Ui, here: &mut Here, arriving: &mut Arriving) -> Option<bool> {
    let Arriving { arrival, with_commands, is_open } = arriving;
    let changes = arrival.changes(&here.desktop.settings, *with_commands);
    let mut wanted = None;
    ui.space(10.0);
    if !arrival.commands.is_empty() {
        let text = here.say("Some keys in this file run a command. Take them only if the file is from you.");
        ui.add(Banner::warning(text.as_str()));
        ui.space(6.0);
    }
    card(ui, here, |ui, here| {
        let (name, note) = (here.say("This is what changes"), here.say("You can go back afterwards"));
        let note = if changes.is_empty() { here.say("Everything is like that already") } else { note };
        row(ui, here, &name, &note, |ui, here| {
            if ui.button(&*here.say("Cancel")).clicked {
                wanted = Some(false);
            }
            ui.enabled(!changes.is_empty(), |ui| {
                if ui.prominent_button(&*here.say("Use it")).clicked {
                    wanted = Some(true);
                }
            });
        });
        if !arrival.commands.is_empty() {
            let name = here.say("Also the keys that run a command");
            row(ui, here, &name, "", |ui, _| {
                if let Some(is) = toggle(ui, &name, *with_commands) {
                    *with_commands = is;
                }
            });
            for (number, (keys, does)) in arrival.commands.iter().enumerate() {
                ui.keyed(("command", number), |ui| {
                    row(ui, here, &clean_to(&shown(keys), LONGEST), &clean_to(does, 200), |_, _| {});
                });
            }
        }
        for (page, title) in PLACES {
            let count = changes.iter().filter(|change| page_of(change.name) == page).count();
            if count > 0 {
                row(ui, here, &here.say(title), "", |ui, _| amount(ui, &count.to_string()));
            }
        }
        if !changes.is_empty() {
            let name = here.say("Each of them");
            row(ui, here, &name, "", |ui, _| {
                if let Some(is) = toggle(ui, &name, *is_open) {
                    *is_open = is;
                }
            });
        }
        for change in changes.iter().filter(|_| *is_open) {
            let plain = |value: &plumora_look::settings::Value| clean_to(value.to_string().trim(), LONGEST);
            // As it stands in the file with the settings, from the left to the right.
            let note = format!("\u{2066}{}  ⇒  {}\u{2069}", plain(&change.before), plain(&change.after));
            row(ui, here, change.name, &note, |_, _| {});
        }
    });
    if !arrival.skipped.is_empty() {
        let names = clean_to(&arrival.skipped.join(", "), 400);
        here.note(ui, &here.fill("Left out, as it is unknown or not for this computer: {names}", &[("names", &names)]));
    }
    wanted
}

/// The pages by the first part of the names of their settings.
const PLACES: [(&str, &str); 16] = [
    ("look desktop", to_say("Personalize")),
    ("bar menu", to_say("Bar")),
    ("windows shelf", to_say("Windows")),
    ("access", to_say("Easier to use")),
    ("screens screen_time", to_say("Display")),
    ("network", to_say("Network")),
    ("sound", to_say("Sound")),
    ("mouse touchpad pointer", to_say("Mouse and touchpad")),
    ("keyboard", to_say("Keyboard")),
    ("keyboard.keys shot video", to_say("Shortcuts")),
    ("power", to_say("Power")),
    ("programs files", to_say("Usual programs")),
    ("notices", to_say("Notifications")),
    ("lock clipboard", to_say("Privacy and security")),
    ("time alarms", to_say("Date and time")),
    ("clean crashes", to_say("Storage")),
];

fn page_of(name: &str) -> &'static str {
    let first = name.split('.').next().unwrap_or_default();
    let has = |word: &str| PLACES.iter().map(|(page, _)| *page).find(|page| page.split(' ').any(|one| one == word));
    has(name).or_else(|| has(first)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, vec2};
    use plumora_look::Desktop;
    use plumora_look::settings::{ALL, Arrival};

    use super::{page_of, preview};
    use crate::here::{Computer, Here};
    use crate::moving::Arriving;

    #[test]
    fn every_setting_that_can_come_is_counted() {
        let of_the_computer = ["pen.all", "language.desktop", "language.formats"];
        for setting in ALL.iter().filter(|setting| !of_the_computer.contains(&setting.name())) {
            assert!(!page_of(setting.name()).is_empty(), "{}", setting.name());
        }
        assert_eq!((page_of("keyboard.keys"), page_of("keyboard.caps")), ("keyboard.keys shot video", "keyboard"));
    }

    #[test]
    fn a_file_is_shown_before_it_changes_anything() {
        let text =
            "[moving]\nversion = 1\n[look]\ndark = true\n[new]\na = 1\n[keyboard]\nkeys = [\"super+b = run x\"]\n";
        let arrival = Arrival::read(text).unwrap();
        let mut arriving = Arriving { arrival, with_commands: true, is_open: true };
        let (mut desktop, mut computer) = (Desktop::new(&[]), Computer::default());
        let mut ctx = Context::new(TextEngine::from_fonts([]));
        for number in 0..3 {
            ctx.run(Viewport::new(vec2(600.0, 900.0), 1.0), f64::from(number), [], |ctx| {
                Ui::root(ctx, |ui| {
                    let (desktop, computer) = (&mut desktop, &mut computer);
                    let mut here = Here { desktop, computer, mark: None, is_mirrored: false, is_first: true };
                    assert_eq!(preview(ui, &mut here, &mut arriving), None);
                    assert!(ui.cursor().y > 300.0);
                });
            });
        }
    }
}
