//! How windows look, which one is used, and what the corners of the screen do.

use alovira::Ui;
use plumora_look::settings::{
    BOTTOM_LEFT, BOTTOM_RIGHT, CORNERS, FOLLOW, GAP, RAISE, REMEMBER, SHADOWS, SPACES, SWITCHER, TEARING, TOP_LEFT,
    TOP_RIGHT,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, choice, number, switch};

const ROOM: &str = to_say("Room around windows");
const ROUND: &str = to_say("Round corners");
const SHADOW: &str = to_say("Shadows");
const FOLLOWS: &str = to_say("Use the window below the pointer");
const FRONT: &str = to_say("Bring it to the front too");
const AGAIN: &str = to_say("Open windows where they were the last time");
const GAMES: &str = to_say("Games show each picture at once");
const ALT_TAB: &str = to_say("Alt+Tab shows");
const COUNT: &str = to_say("Workspaces");
const PLACES: &str = to_say("Corners of the screen");

pub const FINDS: &[&str] = &[ROOM, ROUND, SHADOW, FOLLOWS, FRONT, AGAIN, GAMES, ALT_TAB, COUNT, PLACES];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        number(ui, here, ROOM, to_say("Where they share the screen"), &GAP, " px");
        number(ui, here, ROUND, "", &CORNERS, " px");
        switch(ui, here, SHADOW, "", &SHADOWS);
    });
    card(ui, here, |ui, here| {
        switch(ui, here, FOLLOWS, to_say("Without a click"), &FOLLOW);
        if here.desktop.settings.get(&FOLLOW) {
            switch(ui, here, FRONT, "", &RAISE);
        }
        switch(ui, here, AGAIN, "", &REMEMBER);
        switch(ui, here, GAMES, to_say("Faster, but the picture can tear"), &TEARING);
        choice(ui, here, ALT_TAB, &SWITCHER, &[to_say("Pictures of the windows"), to_say("Icons"), to_say("Names")]);
        number(ui, here, COUNT, to_say("As many as there are after the login"), &SPACES, "");
    });
    let heading = here.say(PLACES);
    here.heading(ui, &heading);
    let does = [
        to_say("Nothing"),
        to_say("Show the desktop"),
        to_say("Next workspace"),
        to_say("Workspace before"),
        to_say("Overview"),
    ];
    card(ui, here, |ui, here| {
        choice(ui, here, to_say("At the top left"), &TOP_LEFT, &does);
        choice(ui, here, to_say("At the top right"), &TOP_RIGHT, &does);
        choice(ui, here, to_say("At the bottom left"), &BOTTOM_LEFT, &does);
        choice(ui, here, to_say("At the bottom right"), &BOTTOM_RIGHT, &does);
    });
}
