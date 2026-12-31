//! The titles of windows: what clicks on them do, and which buttons they have. The window manager hears of the clicks,
//! and those who draw titles of the buttons.

use crate::kinds::{Choice, Switch};
use crate::setting::Setting;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Nothing,
    /// As large as the screen, or as before.
    Fill,
    /// Only as high as it.
    Down,
    /// Only the title stays, or all of it is there again.
    Roll,
    Hide,
    /// Behind the others.
    Lower,
    Menu,
}

impl Click {
    /// The same in the words of the window manager.
    pub fn does(self) -> &'static str {
        match self {
            Self::Nothing => "none",
            Self::Fill => "maximize",
            Self::Down => "maximize down",
            Self::Roll => "if rolled then unroll else roll",
            Self::Hide => "hide",
            Self::Lower => "lower",
            Self::Menu => "menu",
        }
    }
}

pub static DOUBLE_CLICK: Setting<Choice<Click>> = Setting {
    name: "windows.double_click",
    kind: Choice(&[
        ("fill", Click::Fill),
        ("down", Click::Down),
        ("roll", Click::Roll),
        ("hide", Click::Hide),
        ("lower", Click::Lower),
        ("nothing", Click::Nothing),
    ]),
};

pub static MIDDLE_CLICK: Setting<Choice<Click>> = Setting {
    name: "windows.middle_click",
    kind: Choice(&[
        ("nothing", Click::Nothing),
        ("lower", Click::Lower),
        ("roll", Click::Roll),
        ("hide", Click::Hide),
        ("fill", Click::Fill),
    ]),
};

pub static RIGHT_CLICK: Setting<Choice<Click>> = Setting {
    name: "windows.right_click",
    kind: Choice(&[
        ("menu", Click::Menu),
        ("lower", Click::Lower),
        ("roll", Click::Roll),
        ("hide", Click::Hide),
        ("nothing", Click::Nothing),
    ]),
};

/// Whether the wheel on a title rolls the window up and down.
pub static WHEEL_ROLLS: Setting<Switch> = Setting { name: "windows.wheel_rolls", kind: Switch(false) };

/// At which end of a title the buttons are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Where lines end in the language of the desktop.
    Usual,
    Left,
    Right,
}

pub static BUTTONS: Setting<Choice<End>> = Setting {
    name: "windows.buttons",
    kind: Choice(&[("usual", End::Usual), ("left", End::Left), ("right", End::Right)]),
};

/// Whether there is one that puts the window away, and one that fills the screen. The one that closes is always there.
pub static HIDE_BUTTON: Setting<Switch> = Setting { name: "windows.hide_button", kind: Switch(true) };
pub static FILL_BUTTON: Setting<Switch> = Setting { name: "windows.fill_button", kind: Switch(true) };
