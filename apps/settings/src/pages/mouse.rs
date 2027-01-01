//! The mouse, the touchpad and the pointer.

use alovira::Ui;
use plumora_look::settings::{
    Button, HIDE_AFTER, HIDE_POINTER, MIDDLE_PASTE, MOUSE_ANGLE, MOUSE_BUTTON, MOUSE_BUTTON_LOCK, MOUSE_EVEN,
    MOUSE_LEFT_HANDED, MOUSE_MIDDLE, MOUSE_NATURAL, MOUSE_SCROLL, MOUSE_SPEED, Order, POINTER_SIZE, POINTER_THEME,
    TOUCHPAD_CLICK, TOUCHPAD_DRAG, TOUCHPAD_EVEN, TOUCHPAD_FINGERS, TOUCHPAD_LEFT_HANDED, TOUCHPAD_LOCK,
    TOUCHPAD_NATURAL, TOUCHPAD_ORDER, TOUCHPAD_REST, TOUCHPAD_SCROLL, TOUCHPAD_SCROLLS, TOUCHPAD_SPEED, TOUCHPAD_TAP,
    TOUCHPAD_TYPING,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::pages::pens::{self, PEN};
use crate::pages::swipes::{self, FOUR, THREE};
use crate::rows::{card, choice, number, switch, theme};

const MOUSE: &str = to_say("Mouse");
const TOUCHPAD: &str = to_say("Touchpad");
const POINTER: &str = to_say("Pointer");
const SPEED: &str = to_say("Speed of the pointer");
const SCROLL: &str = to_say("How far it scrolls");
const NATURAL: &str = to_say("Move the page and not the view");
const LEFT: &str = to_say("For the left hand");
const EVEN: &str = to_say("Always as fast as the hand");
const MIDDLE: &str = to_say("Both buttons are the middle one");
const ANGLE: &str = to_say("Turned in the hand");
const PASTE: &str = to_say("The middle button writes what is marked");
const BUTTON: &str = to_say("Hold a button and move to scroll");
const ONCE: &str = to_say("Press it once in place of holding it");
const HIDE: &str = to_say("Hide it while you type");
const AFTER: &str = to_say("Hide it when nobody moves it");
const TAP: &str = to_say("Tap to click");
const DRAG: &str = to_say("Tap and drag");
const TYPING: &str = to_say("Rest while you type");
const SIZE: &str = to_say("Size of the pointer");
const LOOK: &str = to_say("Look of the pointer");
const MORE: &str = to_say("More for the touchpad");
const WAY: &str = to_say("Scroll with");
const PRESS: &str = to_say("The right button when you press it down");
const ORDER: &str = to_say("Two fingers are");
const LIFT: &str = to_say("Lift the finger while you drag");
const FINGERS: &str = to_say("Drag without a tap");
const REST: &str = to_say("Switch the touchpad off");

pub const FINDS: &[&str] = &[
    MOUSE, TOUCHPAD, POINTER, SPEED, SCROLL, NATURAL, LEFT, EVEN, MIDDLE, ANGLE, PASTE, BUTTON, HIDE, AFTER, TAP, DRAG,
    TYPING, SIZE, LOOK, MORE, WAY, PRESS, ORDER, LIFT, FINGERS, REST, THREE, FOUR, PEN,
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(MOUSE);
    here.heading(ui, &heading);
    ui.keyed(MOUSE, |ui| mouse(ui, here));
    let heading = here.say(TOUCHPAD);
    here.heading(ui, &heading);
    ui.keyed(TOUCHPAD, |ui| touchpad(ui, here));
    pens::draw(ui, here);
    let (heading, seconds) = (here.say(POINTER), here.say(" s"));
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        number(ui, here, SIZE, to_say("Open programs follow after a restart"), &POINTER_SIZE, " px");
        theme(ui, here, LOOK, &POINTER_THEME, "cursors", "default");
        switch(ui, here, HIDE, "", &HIDE_POINTER);
        number(ui, here, AFTER, to_say("0 is never"), &HIDE_AFTER, &seconds);
    });
    ui.keyed("swipes", |ui| swipes::draw(ui, here));
    let heading = here.say(MORE);
    here.heading(ui, &heading);
    ui.keyed(MORE, |ui| more(ui, here));
}

fn mouse(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        number(ui, here, SPEED, "", &MOUSE_SPEED, "");
        switch(ui, here, EVEN, to_say("Good for games"), &MOUSE_EVEN);
        number(ui, here, SCROLL, "", &MOUSE_SCROLL, " %");
        switch(ui, here, NATURAL, to_say("As on a phone"), &MOUSE_NATURAL);
        switch(ui, here, LEFT, to_say("Changes the buttons with each other"), &MOUSE_LEFT_HANDED);
        switch(ui, here, MIDDLE, to_say("When they are pressed at once"), &MOUSE_MIDDLE);
        switch(ui, here, PASTE, "", &MIDDLE_PASTE);
        number(ui, here, ANGLE, to_say("For a mouse or a trackball that does not lie straight"), &MOUSE_ANGLE, "°");
        let buttons =
            [to_say("No button"), MIDDLE_BUTTON, RIGHT_BUTTON, to_say("The back button"), to_say("The forward button")];
        choice(ui, here, BUTTON, &MOUSE_BUTTON, &buttons);
        if here.desktop.settings.get(&MOUSE_BUTTON) != Button::No {
            switch(ui, here, ONCE, "", &MOUSE_BUTTON_LOCK);
        }
    });
}

const RIGHT_BUTTON: &str = to_say("The right button");
const MIDDLE_BUTTON: &str = to_say("The middle button");

fn touchpad(ui: &mut Ui, here: &mut Here) {
    card(ui, here, |ui, here| {
        number(ui, here, SPEED, "", &TOUCHPAD_SPEED, "");
        let two = match here.desktop.settings.get(&TOUCHPAD_ORDER) {
            Order::RightMiddle => to_say("Two fingers are the right button"),
            Order::MiddleRight => to_say("Two fingers are the middle button"),
        };
        switch(ui, here, TAP, two, &TOUCHPAD_TAP);
        switch(ui, here, DRAG, "", &TOUCHPAD_DRAG);
        switch(ui, here, NATURAL, to_say("As on a phone"), &TOUCHPAD_NATURAL);
        number(ui, here, SCROLL, "", &TOUCHPAD_SCROLL, " %");
        switch(ui, here, TYPING, "", &TOUCHPAD_TYPING);
        choice(ui, here, REST, &TOUCHPAD_REST, &[to_say("Never"), to_say("While there is a mouse"), to_say("Always")]);
        switch(ui, here, LEFT, to_say("Changes the buttons with each other"), &TOUCHPAD_LEFT_HANDED);
    });
}

/// What few people look for.
fn more(ui: &mut Ui, here: &mut Here) {
    const USUAL: &str = to_say("As usual");
    const TWO: &str = to_say("Two fingers");
    card(ui, here, |ui, here| {
        choice(ui, here, ORDER, &TOUCHPAD_ORDER, &[RIGHT_BUTTON, MIDDLE_BUTTON]);
        choice(ui, here, PRESS, &TOUCHPAD_CLICK, &[USUAL, to_say("The corner at the right"), TWO]);
        let ways = [USUAL, TWO, to_say("One finger at the edge"), to_say("Nothing")];
        choice(ui, here, WAY, &TOUCHPAD_SCROLLS, &ways);
        choice(
            ui,
            here,
            FINGERS,
            &TOUCHPAD_FINGERS,
            &[to_say("Never"), to_say("Three fingers"), to_say("Four fingers")],
        );
        if here.desktop.settings.get(&TOUCHPAD_DRAG) {
            let holds = [to_say("Never"), to_say("For a moment"), to_say("Until the next tap")];
            choice(ui, here, LIFT, &TOUCHPAD_LOCK, &holds);
        }
        switch(ui, here, EVEN, "", &TOUCHPAD_EVEN);
    });
}
