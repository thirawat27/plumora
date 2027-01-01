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

/// What a corner of the screen does when the pointer rests in it, or a touchpad when fingers swipe over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Nothing,
    Desktop,
    Next,
    Previous,
    /// All windows and workspaces small.
    Overview,
    /// Closes the overview.
    Leave,
    /// The windows of the workspace lie side by side, and the next time in another way.
    Arrange,
    Fill,
    Start,
}

const CORNER: Choice<Does> = Choice(&[
    ("nothing", Does::Nothing),
    ("desktop", Does::Desktop),
    ("next", Does::Next),
    ("previous", Does::Previous),
    ("overview", Does::Overview),
    ("arrange", Does::Arrange),
    ("start", Does::Start),
]);

pub static TOP_LEFT: Setting<Choice<Does>> = Setting { name: "windows.top_left", kind: CORNER };
pub static TOP_RIGHT: Setting<Choice<Does>> = Setting { name: "windows.top_right", kind: CORNER };
pub static BOTTOM_LEFT: Setting<Choice<Does>> = Setting { name: "windows.bottom_left", kind: CORNER };
pub static BOTTOM_RIGHT: Setting<Choice<Does>> = Setting { name: "windows.bottom_right", kind: CORNER };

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
/// How many degrees it lies turned to the right in the hand.
pub static MOUSE_ANGLE: Setting<Number> =
    Setting { name: "mouse.angle", kind: Number { usual: 0, least: 0, most: 359 } };

/// The button that scrolls while somebody holds it and moves the mouse, for those without a wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    No,
    Middle,
    Right,
    Back,
    Forward,
}

pub static MOUSE_BUTTON: Setting<Choice<Button>> = Setting {
    name: "mouse.scroll_button",
    kind: Choice(&[
        ("no", Button::No),
        ("middle", Button::Middle),
        ("right", Button::Right),
        ("back", Button::Back),
        ("forward", Button::Forward),
    ]),
};

/// Whether it is pressed once and once more, and not held.
pub static MOUSE_BUTTON_LOCK: Setting<Switch> = Setting { name: "mouse.scroll_lock", kind: Switch(false) };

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

/// Whether each window keeps the language that somebody has written in it last.
pub static KEEP_LAYOUT: Setting<Switch> = Setting { name: "keyboard.by_window", kind: Switch(false) };

/// Whether Shift, Ctrl, Alt and Super count for the next key when they are tapped.
pub static STICKY: Setting<Switch> = Setting { name: "keyboard.one_by_one", kind: Switch(false) };

/// Whether five taps of Shift switch that on and off.
pub static STICKY_SHIFT: Setting<Switch> = Setting { name: "keyboard.five_shifts", kind: Switch(false) };

/// For how many milliseconds a key has to be held until it counts.
pub static SLOW: Setting<Number> = Setting { name: "keyboard.slow", kind: Number { usual: 0, least: 0, most: 2000 } };

/// For how many milliseconds the same key does not count again.
pub static BOUNCE: Setting<Number> =
    Setting { name: "keyboard.bounce", kind: Number { usual: 0, least: 0, most: 2000 } };

/// Whether the numbers at the right side move the pointer.
pub static MOUSE_KEYS: Setting<Switch> = Setting { name: "keyboard.pointer", kind: Switch(false) };

/// How many points in a second it goes then, once a key is held for a second.
pub static MOUSE_KEYS_SPEED: Setting<Number> =
    Setting { name: "keyboard.pointer_speed", kind: Number { usual: 600, least: 50, most: 3000 } };

/// After how many milliseconds a pointer that rests clicks. 0 is never.
pub static REST_CLICK: Setting<Number> =
    Setting { name: "mouse.rest_click", kind: Number { usual: 0, least: 0, most: 5000 } };

/// How much larger the screen gets with each press of the keys for it, in percent.
pub static ZOOM_STEP: Setting<Number> =
    Setting { name: "access.zoom_step", kind: Number { usual: 125, least: 105, most: 400 } };

/// How wide the part around the pointer is that gets larger. 0 is the whole screen.
pub static ZOOM_LENS: Setting<Number> =
    Setting { name: "access.zoom_lens", kind: Number { usual: 0, least: 0, most: 4000 } };

/// Whether edges are soft in it, or each point a square.
pub static ZOOM_SMOOTH: Setting<Switch> = Setting { name: "access.zoom_smooth", kind: Switch(true) };

/// Whether the middle button writes what was marked last.
pub static MIDDLE_PASTE: Setting<Switch> = Setting { name: "mouse.paste", kind: Switch(true) };

/// Whether the pointer is hidden while somebody types.
pub static HIDE_POINTER: Setting<Switch> = Setting { name: "pointer.hide_typing", kind: Switch(false) };

/// After how many seconds it is hidden when nobody moves it. 0 is never.
pub static HIDE_AFTER: Setting<Number> =
    Setting { name: "pointer.hide_after", kind: Number { usual: 0, least: 0, most: 60 } };

/// Whether a program opens its window again where it was the last time.
pub static REMEMBER: Setting<Switch> = Setting { name: "windows.remember", kind: Switch(false) };

/// Whether a game that fills the screen may show each picture at once.
pub static TEARING: Setting<Switch> = Setting { name: "windows.tearing", kind: Switch(false) };

/// How the windows are shown from which somebody chooses with Alt and Tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switcher {
    Pictures,
    Icons,
    Names,
}

pub static SWITCHER: Setting<Choice<Switcher>> = Setting {
    name: "windows.switcher",
    kind: Choice(&[("pictures", Switcher::Pictures), ("icons", Switcher::Icons), ("names", Switcher::Names)]),
};
