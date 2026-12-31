//! The settings that the window manager follows: windows, keyboards, mice and the pointer.

use crate::kinds::{Choice, Lines, Names, Number, Switch, Text};
use crate::setting::Setting;

/// The room around windows that share a screen, in points.
pub static GAP: Setting<Number> = Setting { name: "windows.gap", kind: Number { usual: 8, least: 0, most: 48 } };

/// How round their corners are.
pub static CORNERS: Setting<Number> =
    Setting { name: "windows.corners", kind: Number { usual: 12, least: 0, most: 24 } };

pub static SHADOWS: Setting<Switch> = Setting { name: "windows.shadows", kind: Switch(true) };

/// Whether the window below the pointer has the keyboard, and not the one that was clicked.
pub static FOLLOW: Setting<Switch> = Setting { name: "windows.follow", kind: Switch(false) };

/// Whether that window comes to the front as well.
pub static RAISE: Setting<Switch> = Setting { name: "windows.raise", kind: Switch(false) };

/// How many workspaces there are from the beginning.
pub static SPACES: Setting<Number> = Setting { name: "windows.spaces", kind: Number { usual: 4, least: 1, most: 12 } };

/// What the pointer does that rests in a corner of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    Nothing,
    Desktop,
    Next,
    Previous,
}

const CORNER: Choice<Corner> = Choice(&[
    ("nothing", Corner::Nothing),
    ("desktop", Corner::Desktop),
    ("next", Corner::Next),
    ("previous", Corner::Previous),
]);

pub static TOP_LEFT: Setting<Choice<Corner>> = Setting { name: "windows.top_left", kind: CORNER };
pub static TOP_RIGHT: Setting<Choice<Corner>> = Setting { name: "windows.top_right", kind: CORNER };
pub static BOTTOM_LEFT: Setting<Choice<Corner>> = Setting { name: "windows.bottom_left", kind: CORNER };
pub static BOTTOM_RIGHT: Setting<Choice<Corner>> = Setting { name: "windows.bottom_right", kind: CORNER };

/// The names of XKB, such as `us` or `us(dvorak)`. None is that of the system.
pub static LAYOUTS: Setting<Names> = Setting { name: "keyboard.layouts", kind: Names(&[]) };

/// What Caps Lock is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caps {
    Usual,
    Escape,
    Ctrl,
    Nothing,
}

pub static CAPS: Setting<Choice<Caps>> = Setting {
    name: "keyboard.caps",
    kind: Choice(&[("usual", Caps::Usual), ("escape", Caps::Escape), ("ctrl", Caps::Ctrl), ("nothing", Caps::Nothing)]),
};

/// How often a key that is held comes again in a second.
pub static REPEAT: Setting<Number> =
    Setting { name: "keyboard.repeat", kind: Number { usual: 25, least: 0, most: 80 } };

/// After how many milliseconds that begins.
pub static DELAY: Setting<Number> =
    Setting { name: "keyboard.delay", kind: Number { usual: 600, least: 150, most: 1500 } };

/// Whether the keys at the right side write numbers from the beginning.
pub static NUMBERS: Setting<Switch> = Setting { name: "keyboard.numbers", kind: Switch(false) };

/// Keys that do something else than usual, in the words of the window manager: `super+b = run firefox`.
pub static KEYS: Setting<Lines> = Setting { name: "keyboard.keys", kind: Lines };

/// How screens are used, in the words of the window manager: `HDMI-A-1 = scale 1.5, place 1280 0`.
pub static SCREENS: Setting<Lines> = Setting { name: "screens.all", kind: Lines };

const SPEED: Number = Number { usual: 0, least: -100, most: 100 };
/// In percent.
const SCROLL: Number = Number { usual: 100, least: 25, most: 400 };

pub static MOUSE_SPEED: Setting<Number> = Setting { name: "mouse.speed", kind: SPEED };
pub static MOUSE_EVEN: Setting<Switch> = Setting { name: "mouse.even", kind: Switch(false) };
pub static MOUSE_NATURAL: Setting<Switch> = Setting { name: "mouse.natural", kind: Switch(false) };
pub static MOUSE_LEFT_HANDED: Setting<Switch> = Setting { name: "mouse.left_handed", kind: Switch(false) };
pub static MOUSE_SCROLL: Setting<Number> = Setting { name: "mouse.scroll", kind: SCROLL };
pub static MOUSE_MIDDLE: Setting<Switch> = Setting { name: "mouse.middle", kind: Switch(false) };

pub static TOUCHPAD_SPEED: Setting<Number> = Setting { name: "touchpad.speed", kind: SPEED };
pub static TOUCHPAD_NATURAL: Setting<Switch> = Setting { name: "touchpad.natural", kind: Switch(true) };
pub static TOUCHPAD_LEFT_HANDED: Setting<Switch> = Setting { name: "touchpad.left_handed", kind: Switch(false) };
pub static TOUCHPAD_SCROLL: Setting<Number> = Setting { name: "touchpad.scroll", kind: SCROLL };
pub static TOUCHPAD_TAP: Setting<Switch> = Setting { name: "touchpad.tap", kind: Switch(true) };
pub static TOUCHPAD_DRAG: Setting<Switch> = Setting { name: "touchpad.drag", kind: Switch(true) };
/// Whether it rests while somebody types.
pub static TOUCHPAD_TYPING: Setting<Switch> = Setting { name: "touchpad.typing", kind: Switch(true) };

pub static POINTER_SIZE: Setting<Number> =
    Setting { name: "pointer.size", kind: Number { usual: 24, least: 16, most: 96 } };

/// The theme of the pointer. `default` is that of the system.
pub static POINTER_THEME: Setting<Text> = Setting { name: "pointer.theme", kind: Text("default") };
