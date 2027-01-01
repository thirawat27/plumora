//! What makes the desktop easier to see and to use.

use alovira::Ui;
use plumora_look::settings::{
    BLUR, BOUNCE, CONTRAST, DELAY, MOUSE_KEYS, MOUSE_KEYS_SPEED, POINTER_SIZE, READER, REST_CLICK, SCREEN_KEYS, SLOW,
    STICKY, STICKY_SHIFT, STILL, TABLET, ZOOM_LENS, ZOOM_SMOOTH, ZOOM_STEP,
};
use plumora_look::words::to_say;

use crate::here::Here;
use crate::rows::{card, noted_choice, number, switch};

const CONTRAST_NAME: &str = to_say("More contrast");
const STILL_NAME: &str = to_say("Nothing moves by itself");
const BLUR_NAME: &str = to_say("See-through panels");
const POINTER: &str = to_say("Size of the pointer");
const WAIT: &str = to_say("Wait before a held key repeats");
const ONE_BY_ONE: &str = to_say("Press Shift, Ctrl and Alt one after the other");
const SHIFTS: &str = to_say("Five taps of Shift switch that on and off");
const HELD: &str = to_say("Keys count only when they are held");
const TWICE: &str = to_say("Do not count a key twice");
const BY_KEYS: &str = to_say("Move the pointer with the numbers");
const FAST: &str = to_say("How fast the numbers move it");
const RESTS: &str = to_say("Click when the pointer rests");
const SEE: &str = to_say("Seeing");
const READS: &str = to_say("Read the screen aloud");
const STEP: &str = to_say("How much larger with each press");
const LENS: &str = to_say("Only around the pointer");
const SOFT: &str = to_say("Soft edges in the larger picture");
const LARGER: &str = to_say("Magnifier");
const HANDS: &str = to_say("Keyboard and mouse");
const KEYPAD: &str = to_say("Keyboard on the screen");
const TABLET_NAME: &str = to_say("Tablet mode");
const FINGERS: &str = to_say("Fingers");

pub const FINDS: &[&str] = &[
    READS,
    CONTRAST_NAME,
    STILL_NAME,
    STEP,
    LENS,
    SOFT,
    POINTER,
    WAIT,
    KEYPAD,
    TABLET_NAME,
    ONE_BY_ONE,
    SHIFTS,
    HELD,
    TWICE,
    BY_KEYS,
    FAST,
    RESTS,
];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(SEE);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        switch(ui, here, READS, to_say("Super + Ctrl + Enter does it anywhere. It needs the program Orca"), &READER);
        switch(ui, here, CONTRAST_NAME, to_say("Lines and letters are easier to see"), &CONTRAST);
        switch(ui, here, STILL_NAME, to_say("Menus and windows open at once"), &STILL);
        switch(ui, here, BLUR_NAME, to_say("What is behind shines through, blurred"), &BLUR);
        number(ui, here, POINTER, "", &POINTER_SIZE, "");
    });
    let heading = here.say(LARGER);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        number(ui, here, STEP, to_say("Super and = or -. Shortcuts has other keys"), &ZOOM_STEP, "%");
        number(ui, here, LENS, to_say("How wide that part is. 0 is the whole screen"), &ZOOM_LENS, "");
        switch(ui, here, SOFT, to_say("Without it each point is a square"), &ZOOM_SMOOTH);
    });
    let heading = here.say(FINGERS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        let comes = [to_say("In tablet mode"), to_say("Whenever you write"), to_say("Only when you ask")];
        noted_choice(ui, here, KEYPAD, to_say("Super + Ctrl + O opens it anywhere"), &SCREEN_KEYS, &comes);
        let is = [to_say("Without a keyboard"), to_say("On"), to_say("Off")];
        noted_choice(ui, here, TABLET_NAME, to_say("The bar is larger, and keys come on the screen"), &TABLET, &is);
    });
    let heading = here.say(HANDS);
    here.heading(ui, &heading);
    card(ui, here, |ui, here| {
        switch(ui, here, ONE_BY_ONE, to_say("A tap counts for the next key"), &STICKY);
        if !here.desktop.settings.get(&STICKY) {
            switch(ui, here, SHIFTS, to_say("Tap it quickly"), &STICKY_SHIFT);
        }
        number(ui, here, WAIT, to_say("Longer if your hands need more time"), &DELAY, " ms");
        number(ui, here, HELD, to_say("Against keys that are touched by mistake"), &SLOW, " ms");
        number(ui, here, TWICE, to_say("For hands that tremble"), &BOUNCE, " ms");
        switch(ui, here, BY_KEYS, to_say("Those at the right side of the keyboard"), &MOUSE_KEYS);
        if here.desktop.settings.get(&MOUSE_KEYS) {
            number(ui, here, FAST, "", &MOUSE_KEYS_SPEED, "");
        }
        number(ui, here, RESTS, to_say("0 is never"), &REST_CLICK, " ms");
    });
}
