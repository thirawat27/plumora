//! The pens of drawing tablets, as long as there is one.

use alovira::Ui;
use plumora_look::settings::{Kind, PENS};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pens::{Use, line_name, pens};
use crate::rows::{card, one_of, one_of_said, row, toggle};

pub const PEN: &str = to_say("Pen");

/// A card for each.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    const AGAIN: f64 = 2.0;
    let (id, now) = (ui.name("pens"), ui.ctx.time());
    let known: Option<(f64, Vec<String>)> = ui.ctx.get(id);
    let (read, all) = known.filter(|(read, _)| now - read < AGAIN).unwrap_or_else(|| (now, pens()));
    for name in &all {
        let heading = here.fill("Pen: {name}", &[("name", name)]);
        here.heading(ui, &heading);
        ui.keyed(("pen", name), |ui| pen(ui, here, name));
    }
    ui.ctx.set(id, Some((read, all)));
}

fn pen(ui: &mut Ui, here: &mut Here, name: &str) {
    let mut lines = here.desktop.settings.get(&PENS);
    let known = lines.iter().find(|(pen, _)| *pen == line_name(name));
    let before = Use::read(known.map(|(_, is)| is.as_str()).unwrap_or_default());
    let mut now = before.clone();
    card(ui, here, |ui, here| {
        let screens: Vec<String> = here.desktop.screens.iter().map(|screen| screen.name.clone()).collect();
        let names: Vec<String> = [here.say("All screens")].into_iter().chain(screens.iter().cloned()).collect();
        let is = now.get("screen");
        let mut place =
            if is.is_empty() { 0 } else { screens.iter().position(|one| one == is).map_or(usize::MAX, |it| it + 1) };
        let said = here.say("Writes on");
        row(ui, here, &said, "", |ui, _| {
            if one_of_said(ui, &said, &mut place, &names) {
                now.set("screen", place.checked_sub(1).map_or("", |place| &screens[place]));
            }
        });
        const AREAS: [&str; 4] = ["", "0% 0% 50% 100%", "50% 0% 100% 100%", "25% 25% 75% 75%"];
        let names = [to_say("All of it"), to_say("Left half"), to_say("Right half"), to_say("The middle")];
        part(ui, here, &mut now, "area", to_say("Used part of the tablet"), &AREAS, &names);
        const PRESSURES: [&str; 3] = ["", "0% 60%", "20% 100%"];
        let names = [to_say("Usual"), to_say("A light hand"), to_say("A heavy hand")];
        part(ui, here, &mut now, "pressure", to_say("How hard you press"), &PRESSURES, &names);
        let said = here.say("For the left hand");
        let note = here.say("The tablet lies the other way around");
        row(ui, here, &said, &note, |ui, _| {
            if let Some(is) = toggle(ui, &said, now.get("turn") == "over") {
                now.set("turn", if is { "over" } else { "" });
            }
        });
    });
    if now != before {
        let (name, is) = (line_name(name), now.write());
        lines.retain(|(pen, _)| *pen != name);
        if !is.is_empty() {
            lines.push((name, is));
        }
        here.set_written(PENS.name, PENS.kind.write(&lines).to_string());
    }
}

/// One of a few that `word` can be. Another one that somebody has written is shown as none of them.
fn part(ui: &mut Ui, here: &mut Here, pen: &mut Use, word: &str, name: &str, all: &[&str], names: &[&str]) {
    let name = here.say(name);
    let mut place = all.iter().position(|one| *one == pen.get(word)).unwrap_or(usize::MAX);
    row(ui, here, &name, "", |ui, here| {
        if one_of(ui, here, &name, &mut place, names) {
            pen.set(word, all[place]);
        }
    });
}
