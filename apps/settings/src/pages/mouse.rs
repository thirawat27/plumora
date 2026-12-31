//! The mouse, the touchpad and the pointer.

use alovira::Ui;
use plumora_look::settings::{
    HIDE_POINTER, MIDDLE_PASTE, MOUSE_EVEN, MOUSE_LEFT_HANDED, MOUSE_MIDDLE, MOUSE_NATURAL, MOUSE_SCROLL, MOUSE_SPEED,
    POINTER_SIZE, POINTER_THEME, TOUCHPAD_DRAG, TOUCHPAD_LEFT_HANDED, TOUCHPAD_NATURAL, TOUCHPAD_SCROLL,
    TOUCHPAD_SPEED, TOUCHPAD_TAP, TOUCHPAD_TYPING,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, number, switch, theme};

const MOUSE: &str = to_say("Mouse");
const TOUCHPAD: &str = to_say("Touchpad");
const POINTER: &str = to_say("Pointer");
const SPEED: &str = to_say("Speed of the pointer");
const SCROLL: &str = to_say("How far it scrolls");
const NATURAL: &str = to_say("Move the page and not the view");
const LEFT: &str = to_say("For the left hand");
const EVEN: &str = to_say("Always as fast as the hand");
const MIDDLE: &str = to_say("Both buttons are the middle one");
const PASTE: &str = to_say("The middle button writes what is marked");
const HIDE: &str = to_say("Hide it while you type");
const TAP: &str = to_say("Tap to click");
const DRAG: &str = to_say("Tap and drag");
const TYPING: &str = to_say("Rest while you type");
const SIZE: &str = to_say("Size of the pointer");
const LOOK: &str = to_say("Look of the pointer");

pub const FINDS: &[&str] =
    &[MOUSE, TOUCHPAD, POINTER, SPEED, SCROLL, NATURAL, LEFT, EVEN, MIDDLE, PASTE, HIDE, TAP, DRAG, TYPING, SIZE, LOOK];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(MOUSE);
    here.heading(ui, &heading);
    ui.keyed(MOUSE, |ui| {
        card(ui, here, |ui, here| {
            number(ui, here, SPEED, "", &MOUSE_SPEED, "");
            switch(ui, here, EVEN, to_say("Good for games"), &MOUSE_EVEN);
            number(ui, here, SCROLL, "", &MOUSE_SCROLL, " %");
            switch(ui, here, NATURAL, to_say("As on a phone"), &MOUSE_NATURAL);
            switch(ui, here, LEFT, to_say("Changes the buttons with each other"), &MOUSE_LEFT_HANDED);
            switch(ui, here, MIDDLE, to_say("When they are pressed at once"), &MOUSE_MIDDLE);
            switch(ui, here, PASTE, "", &MIDDLE_PASTE);
        });
    });
    let heading = here.say(TOUCHPAD);
    here.heading(ui, &heading);
    ui.keyed(TOUCHPAD, |ui| {
        card(ui, here, |ui, here| {
            number(ui, here, SPEED, "", &TOUCHPAD_SPEED, "");
            switch(ui, here, TAP, to_say("Two fingers are the right button"), &TOUCHPAD_TAP);
            switch(ui, here, DRAG, "", &TOUCHPAD_DRAG);
            switch(ui, here, NATURAL, to_say("As on a phone"), &TOUCHPAD_NATURAL);
            number(ui, here, SCROLL, "", &TOUCHPAD_SCROLL, " %");
            switch(ui, here, TYPING, "", &TOUCHPAD_TYPING);
            switch(ui, here, LEFT, to_say("Changes the buttons with each other"), &TOUCHPAD_LEFT_HANDED);
        });
    });
    let heading = here.say(POINTER);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        number(ui, here, SIZE, to_say("Open programs follow after a restart"), &POINTER_SIZE, " px");
        switch(ui, here, HIDE, "", &HIDE_POINTER);
        theme(ui, here, LOOK, &POINTER_THEME, "cursors", "default");
    });
}
