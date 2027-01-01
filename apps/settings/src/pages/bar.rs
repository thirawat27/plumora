//! The bars.

use alovira::{Icon, ResponseExt, Ui, Widgets, vec2};
use plumora_look::settings::{
    BAR_DATE, BAR_EVERYWHERE, BAR_JOINS, BAR_PERCENT, BAR_SECONDS, BAR_TITLES, BARS, Bar, DARK, Edge, Hides, Kind,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{BETWEEN, amount, card, choice, ground, one_of, press, row, slider, switch};
use crate::small;

const EDGE: &str = to_say("Edge of the screen");
const HIDES: &str = to_say("Hide the bar");
const SIZE: &str = to_say("Size");
const TITLES: &str = to_say("Titles beside the windows");
const EVERYWHERE: &str = to_say("Windows of all workspaces");
const JOINS: &str = to_say("Join the windows of a program");
const PERCENT: &str = to_say("Battery in percent");
const SECONDS: &str = to_say("Seconds");
const DATE: &str = to_say("Date below the time");
const MORE: &str = to_say("Add a bar");

pub const FINDS: &[&str] = &[EDGE, HIDES, SIZE, TITLES, EVERYWHERE, JOINS, PERCENT, SECONDS, DATE, MORE];

const EDGES: [(Edge, &str); 4] = [
    (Edge::Bottom, to_say("At the bottom")),
    (Edge::Top, to_say("At the top")),
    (Edge::Left, to_say("At the left")),
    (Edge::Right, to_say("At the right")),
];
const WHEN: [(Hides, &str); 3] = [
    (Hides::Never, to_say("Never")),
    (Hides::Unused, to_say("While it is not used")),
    (Hides::Covered, to_say("While a window fills the screen")),
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let bars = here.desktop.settings.get(&BARS);
    preview(ui, here, &bars);
    let mut now = bars.clone();
    let count = now.len();
    let mut gone = None;
    for (number, bar) in now.iter_mut().enumerate() {
        if count > 1 {
            let heading = here.fill("Bar {number}", &[("number", &(number + 1).to_string())]);
            here.heading(ui, &heading);
        }
        ui.keyed(number, |ui| card(ui, here, |ui, here| one(ui, here, bar, count > 1, || gone = Some(number))));
    }
    if let Some(number) = gone {
        now.remove(number);
    }
    // The first one at an edge counts, so there is no use for a fifth.
    let free = EDGES.iter().find(|(edge, _)| !now.iter().any(|bar| bar.edge == *edge));
    if let Some((edge, _)) = free {
        let more = here.say(MORE);
        if press(ui, here, &more) {
            now.push(Bar { edge: *edge, parts: Default::default(), ..Bar::default() });
        }
        ui.space(6.0);
    }
    if now != bars {
        here.set_written(BARS.name, BARS.kind.write(&now).to_string());
    }
    here.part(ui, to_say("Windows"));
    card(ui, here, |ui, here| {
        switch(ui, here, TITLES, to_say("As long as there is room"), &BAR_TITLES);
        let joins = [to_say("When there is no room"), to_say("Always"), to_say("Never")];
        choice(ui, here, JOINS, &BAR_JOINS, &joins);
        switch(ui, here, EVERYWHERE, "", &BAR_EVERYWHERE);
    });
    here.part(ui, to_say("Clock and battery"));
    card(ui, here, |ui, here| {
        switch(ui, here, PERCENT, "", &BAR_PERCENT);
        switch(ui, here, SECONDS, "", &BAR_SECONDS);
        switch(ui, here, DATE, "", &BAR_DATE);
    });
}

/// The bars as they lie on the screen.
fn preview(ui: &mut Ui, here: &Here, bars: &[Bar]) {
    let place = ui.allocate(vec2(ui.available_width(), 190.0));
    ground(ui, place);
    let screen = place.shrink(12.0);
    let wide = (screen.height() * 16.0 / 9.0).min(screen.width());
    let screen = alovira::Rect::from_center_size(screen.center(), vec2(wide, screen.height()));
    small::desktop(ui, here, screen, here.desktop.settings.get(&DARK), bars);
    ui.space(BETWEEN - ui.spacing);
}

fn one(ui: &mut Ui, here: &mut Here, bar: &mut Bar, can_go: bool, goes: impl FnOnce()) {
    let name = here.say(EDGE);
    row(ui, here, &name, "", |ui, here| {
        if can_go {
            let tip = here.say("Remove this bar");
            if ui.icon_button(Icon::Trash).tooltip(ui, &tip).clicked {
                goes();
            }
        }
        let mut place = EDGES.iter().position(|(edge, _)| *edge == bar.edge).unwrap_or_default();
        if one_of(ui, here, &name, &mut place, &EDGES.map(|(_, name)| name)) {
            bar.edge = EDGES[place].0;
        }
    });
    let name = here.say(HIDES);
    row(ui, here, &name, "", |ui, here| {
        let mut place = WHEN.iter().position(|(hides, _)| *hides == bar.hides).unwrap_or_default();
        if one_of(ui, here, &name, &mut place, &WHEN.map(|(_, name)| name)) {
            bar.hides = WHEN[place].0;
        }
    });
    let name = here.say(SIZE);
    row(ui, here, &name, "", |ui, _| {
        let now = u32::try_from(bar.size).unwrap_or_default();
        if let Some(size) = slider(ui, &name, now, 44, 88) {
            bar.size = size.into();
        }
        amount(ui, &format!("{now} px"));
    });
}
