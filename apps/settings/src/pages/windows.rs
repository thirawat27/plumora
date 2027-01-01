//! How windows look, what their titles do, which one is used, and what the corners of the screen do.

use alovira::{ResponseExt, TextField, Ui};
use plumora_look::settings::{
    BOTTOM_LEFT, BOTTOM_RIGHT, BUTTONS, CORNERS, Choice, Click, DOUBLE_CLICK, FILL_BUTTON, FOLLOW, GAP, HIDE_BUTTON,
    KEYS, Kind, MIDDLE_CLICK, OWN_SPACES, PLACE, RAISE, REMEMBER, RIGHT_CLICK, SHADOWS, SPACE_NAMES, SPACES, SWITCHER,
    Setting, SpaceNames, TEARING, TOP_LEFT, TOP_RIGHT, WHEEL_ROLLS,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::keys::{WINDOWS, keys_of, shown};
use crate::pages::swipes::does;
use crate::rows::{BETWEEN, card, choice, number, row, switch};

const ROOM: &str = to_say("Room around windows");
const ROUND: &str = to_say("Round corners");
const SHADOW: &str = to_say("Shadows");
const FOLLOWS: &str = to_say("Use the window below the pointer");
const FRONT: &str = to_say("Bring it to the front too");
const AGAIN: &str = to_say("Open windows where they were the last time");
const GAMES: &str = to_say("Games show each picture at once");
const NEW: &str = to_say("New windows open");
const ALT_TAB: &str = to_say("Alt+Tab shows");
const COUNT: &str = to_say("Workspaces");
const BY_NEED: &str = to_say("Workspaces come and go by themselves");
const HOW_MANY: &str = to_say("How many there are");
const NAMES: &str = to_say("Names of the workspaces");
const PLACES: &str = to_say("Corners of the screen");
const TITLES: &str = to_say("Titles of windows");
const DOUBLE: &str = to_say("A double click");
const MIDDLE: &str = to_say("The middle button");
const RIGHT: &str = to_say("The right button");
const WHEEL: &str = to_say("The wheel rolls the window up and down");
const END: &str = to_say("Where the buttons are");
const MINIMIZE: &str = to_say("A button to minimize");
const MAXIMIZE: &str = to_say("A button to maximize");

pub const FINDS: &[&str] = &[
    ROOM, ROUND, SHADOW, FOLLOWS, FRONT, AGAIN, GAMES, ALT_TAB, NEW, COUNT, BY_NEED, HOW_MANY, NAMES, PLACES, TITLES,
    DOUBLE, MIDDLE, RIGHT, WHEEL, END, MINIMIZE, MAXIMIZE,
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        choice(ui, here, ALT_TAB, &SWITCHER, &[to_say("Pictures of the windows"), to_say("Icons"), to_say("Names")]);
        let places = [to_say("In the middle"), to_say("Where there is room"), to_say("At the pointer")];
        choice(ui, here, NEW, &PLACE, &places);
        switch(ui, here, AGAIN, "", &REMEMBER);
        switch(ui, here, FOLLOWS, to_say("Without a click"), &FOLLOW);
        if here.desktop.settings.get(&FOLLOW) {
            switch(ui, here, FRONT, "", &RAISE);
        }
    });
    let lines = here.desktop.settings.get(&KEYS);
    if let Some(keys) = WINDOWS.iter().find(|one| one.does == "arrange next").and_then(|one| keys_of(&lines, one)) {
        let text = "{keys} puts the windows of a workspace side by side, and once more in another way.";
        let text = here.fill(text, &[("keys", &shown(keys))]);
        here.note(ui, &text);
        ui.space(BETWEEN);
    }
    titles(ui, here);
    spaces(ui, here);
    look(ui, here);
    corners(ui, here);
    here.part(ui, to_say("Games"));
    card(ui, here, |ui, here| {
        switch(ui, here, GAMES, to_say("Faster, but the picture can tear"), &TEARING);
    });
}

fn titles(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(TITLES);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        clicks(ui, here, DOUBLE, &DOUBLE_CLICK);
        clicks(ui, here, MIDDLE, &MIDDLE_CLICK);
        clicks(ui, here, RIGHT, &RIGHT_CLICK);
        switch(ui, here, WHEEL, "", &WHEEL_ROLLS);
        choice(ui, here, END, &BUTTONS, &[to_say("Where lines end"), to_say("Left"), to_say("Right")]);
        switch(ui, here, MINIMIZE, "", &HIDE_BUTTON);
        switch(ui, here, MAXIMIZE, "", &FILL_BUTTON);
    });
}

fn clicks(ui: &mut Ui, here: &mut Here, name: &'static str, setting: &Setting<Choice<Click>>) {
    let does = |click| match click {
        Click::Nothing => to_say("Nothing"),
        Click::Fill => to_say("Fill the screen or not"),
        Click::Down => to_say("As high as the screen"),
        Click::Roll => to_say("Show only the title"),
        Click::Hide => to_say("Put the window away"),
        Click::Lower => to_say("Behind the others"),
        Click::Menu => to_say("Menu of the window"),
    };
    let names: Vec<&str> = setting.kind.0.iter().map(|(_, click)| does(*click)).collect();
    choice(ui, here, name, setting, &names);
}

fn spaces(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(COUNT);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        switch(ui, here, BY_NEED, to_say("There is always an empty one at the end"), &OWN_SPACES);
        let is_own = here.desktop.settings.get(&OWN_SPACES);
        if !is_own {
            number(ui, here, HOW_MANY, to_say("As many as there are after the login"), &SPACES, "");
        }
        let now = here.desktop.settings.get(&SPACE_NAMES);
        let named = now.iter().map(|(number, _)| *number).max().unwrap_or_default();
        let count = u32::try_from(here.desktop.settings.get(&SPACES)).unwrap_or(1).max(named);
        for number in 1..=count {
            ui.keyed(number, |ui| space(ui, here, number, &now));
        }
    });
}

/// The name of one of them. It counts once somebody presses Enter or goes on to something else.
fn space(ui: &mut Ui, here: &mut Here, number: u32, all: &[(u32, String)]) {
    let name = here.fill("Name of workspace {number}", &[("number", &number.to_string())]);
    let known = all.iter().find(|(it, _)| *it == number).map(|(_, name)| name.as_str()).unwrap_or_default();
    let id = ui.name("name");
    // What is typed now, and from which name on.
    let (mut typed, before): (String, String) = ui.ctx.get(id);
    if before != known {
        typed = known.to_string();
    }
    let is_done = row(ui, here, &name, "", |ui, here| {
        let hint = here.fill("Workspace {number}", &[("number", &number.to_string())]);
        let field = ui.add(TextField::new(hint.as_str(), &mut typed).name(name.as_str()).width(200.0).max_length(20));
        let was = ui.ctx.get::<bool>(id.with("focus"));
        ui.ctx.set(id.with("focus"), field.focused);
        field.submitted(ui) || (was && !field.focused)
    });
    ui.ctx.set(id, (typed.clone(), known.to_string()));
    let new = typed.replace(',', "").trim().to_string();
    if is_done && new != known {
        let mut all: Vec<_> = all.iter().filter(|(it, _)| *it != number).cloned().collect();
        if SpaceNames::can_be(&new) {
            all.push((number, new));
        }
        all.sort_unstable();
        here.set_written(SPACE_NAMES.name, SPACE_NAMES.kind.write(&all).to_string());
    }
}

fn look(ui: &mut Ui, here: &mut Here) {
    let heading = here.say("Look");
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        number(ui, here, ROOM, to_say("Where they share the screen"), &GAP, " px");
        number(ui, here, ROUND, "", &CORNERS, " px");
        switch(ui, here, SHADOW, "", &SHADOWS);
    });
}

fn corners(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(PLACES);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        does(ui, here, to_say("At the top left"), &TOP_LEFT);
        does(ui, here, to_say("At the top right"), &TOP_RIGHT);
        does(ui, here, to_say("At the bottom left"), &BOTTOM_LEFT);
        does(ui, here, to_say("At the bottom right"), &BOTTOM_RIGHT);
    });
}
