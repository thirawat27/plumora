//! When the computer goes to sleep, and what its own buttons do.

use crate::kinds::{Choice, Number, Switch};
use crate::setting::Setting;

const fn minutes(usual: i64) -> Number {
    Number { usual, least: 0, most: 240 }
}

/// After how many minutes without anybody the computer sleeps, on its battery and plugged in. 0 is never.
pub static SLEEP_ON_BATTERY: Setting<Number> = Setting { name: "power.sleep_on_battery", kind: minutes(20) };
pub static SLEEP_PLUGGED_IN: Setting<Number> = Setting { name: "power.sleep_plugged_in", kind: minutes(0) };

/// Whether it writes what is open to the disk and goes off when the battery is nearly empty while it sleeps.
pub static SLEEP_DEEP: Setting<Switch> = Setting { name: "power.sleep_deep", kind: Switch(false) };

/// Whether closing the lid does what the system is set to, which is to sleep, or nothing.
pub static LID: Setting<Switch> = Setting { name: "power.lid", kind: Switch(true) };

/// What the button does that switches the computer on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerButton {
    /// Asks how somebody wants to leave.
    Asks,
    Sleeps,
    Off,
    Nothing,
}

pub static POWER_BUTTON: Setting<Choice<PowerButton>> = Setting {
    name: "power.button",
    kind: Choice(&[
        ("ask", PowerButton::Asks),
        ("sleep", PowerButton::Sleeps),
        ("off", PowerButton::Off),
        ("nothing", PowerButton::Nothing),
    ]),
};
