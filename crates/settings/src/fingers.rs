//! What fingers do on a touchpad, and the pens of drawing tablets.

use crate::kinds::{Choice, Lines, Switch};
use crate::manager::Does;
use crate::setting::Setting;

/// With what a touchpad scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scrolls {
    /// As its driver finds best.
    Usual,
    Fingers,
    Edge,
    Never,
}

pub static TOUCHPAD_SCROLLS: Setting<Choice<Scrolls>> = Setting {
    name: "touchpad.scroll_way",
    kind: Choice(&[
        ("usual", Scrolls::Usual),
        ("fingers", Scrolls::Fingers),
        ("edge", Scrolls::Edge),
        ("never", Scrolls::Never),
    ]),
};

/// What tells the buttons apart when somebody presses it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Usual,
    Areas,
    Fingers,
}

pub static TOUCHPAD_CLICK: Setting<Choice<Press>> = Setting {
    name: "touchpad.click",
    kind: Choice(&[("usual", Press::Usual), ("areas", Press::Areas), ("fingers", Press::Fingers)]),
};

/// What two and what three fingers are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    RightMiddle,
    MiddleRight,
}

pub static TOUCHPAD_ORDER: Setting<Choice<Order>> = Setting {
    name: "touchpad.tap_order",
    kind: Choice(&[("right-middle", Order::RightMiddle), ("middle-right", Order::MiddleRight)]),
};

/// How long something is still held when the finger leaves the touchpad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    No,
    Short,
    /// Until the next tap.
    Yes,
}

pub static TOUCHPAD_LOCK: Setting<Choice<Holds>> = Setting {
    name: "touchpad.drag_lock",
    kind: Choice(&[("no", Holds::No), ("short", Holds::Short), ("yes", Holds::Yes)]),
};

/// How many fingers drag without a tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drags {
    No,
    Three,
    Four,
}

pub static TOUCHPAD_FINGERS: Setting<Choice<Drags>> = Setting {
    name: "touchpad.drag_fingers",
    kind: Choice(&[("no", Drags::No), ("three", Drags::Three), ("four", Drags::Four)]),
};

/// When a touchpad does nothing at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rests {
    Never,
    /// While there is a mouse.
    Mouse,
    Always,
}

pub static TOUCHPAD_REST: Setting<Choice<Rests>> = Setting {
    name: "touchpad.rest",
    kind: Choice(&[("never", Rests::Never), ("mouse", Rests::Mouse), ("always", Rests::Always)]),
};

pub static TOUCHPAD_EVEN: Setting<Switch> = Setting { name: "touchpad.even", kind: Switch(false) };

const NOTHING: (&str, Does) = ("nothing", Does::Nothing);
const OVERVIEW: (&str, Does) = ("overview", Does::Overview);
const LEAVE: (&str, Does) = ("leave", Does::Leave);
const NEXT: (&str, Does) = ("next", Does::Next);
const PREVIOUS: (&str, Does) = ("previous", Does::Previous);
const DESKTOP: (&str, Does) = ("desktop", Does::Desktop);
const ARRANGE: (&str, Does) = ("arrange", Does::Arrange);
const FILL: (&str, Does) = ("fill", Does::Fill);
const START: (&str, Does) = ("start", Does::Start);

/// The usual one comes first.
const fn swipe(name: &'static str, does: &'static [(&'static str, Does)]) -> Setting<Choice<Does>> {
    Setting { name, kind: Choice(does) }
}

/// With three fingers and with four, to the left, to the right, up and down.
pub static SWIPES: [[Setting<Choice<Does>>; 4]; 2] = [
    [
        swipe("touchpad.three_left", &[NEXT, NOTHING, OVERVIEW, LEAVE, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.three_right", &[PREVIOUS, NOTHING, OVERVIEW, LEAVE, NEXT, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.three_up", &[OVERVIEW, NOTHING, LEAVE, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.three_down", &[LEAVE, NOTHING, OVERVIEW, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
    ],
    [
        swipe("touchpad.four_left", &[NOTHING, OVERVIEW, LEAVE, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.four_right", &[NOTHING, OVERVIEW, LEAVE, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.four_up", &[NOTHING, OVERVIEW, LEAVE, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
        swipe("touchpad.four_down", &[NOTHING, OVERVIEW, LEAVE, NEXT, PREVIOUS, DESKTOP, ARRANGE, FILL, START]),
    ],
];

/// How pens are used, in the words of the window manager: `Wacom Pen = screen DP-1, area 0% 0% 50% 100%`.
pub static PENS: Setting<Lines> = Setting { name: "pen.all", kind: Lines };
