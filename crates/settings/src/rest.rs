//! When the computer goes to sleep, what its own buttons do, and what it cleans up by itself.

use crate::kinds::{Choice, Number, Switch};
use crate::setting::Setting;

const fn minutes(usual: i64) -> Number {
    Number { usual, least: 0, most: 240 }
}

/// After how many minutes without anybody the computer sleeps, on its battery and plugged in. 0 is never.
pub static SLEEP_ON_BATTERY: Setting<Number> = Setting { name: "power.sleep_on_battery", kind: minutes(20) };
pub static SLEEP_PLUGGED_IN: Setting<Number> = Setting { name: "power.sleep_plugged_in", kind: minutes(0) };

/// Whether messages, the charger and another volume are heard.
pub static SOUND_EVENTS: Setting<Switch> = Setting { name: "sound.events", kind: Switch(true) };

/// Nothing happens by itself when nobody uses the computer: no lock, no dark screens and no sleep.
pub static AWAKE: Setting<Switch> = Setting { name: "power.awake", kind: Switch(false) };

/// Whether it writes what is open to the disk and goes off when the battery is nearly empty while it sleeps.
pub static SLEEP_DEEP: Setting<Switch> = Setting { name: "power.sleep_deep", kind: Switch(false) };

/// Whether somebody hears that the battery will be empty before the next event of the day is over.
pub static BEFORE_EVENTS: Setting<Switch> = Setting { name: "power.before_events", kind: Switch(true) };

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

const fn days() -> Number {
    Number { usual: 0, least: 0, most: 180 }
}

/// After how many days something goes for good that is in the trash, goes there from the downloads, and goes for good
/// from what programs keep to be faster. 0 is never.
pub static CLEAN_TRASH: Setting<Number> = Setting { name: "clean.trash", kind: days() };
pub static CLEAN_DOWNLOADS: Setting<Number> = Setting { name: "clean.downloads", kind: days() };
pub static CLEAN_KEPT: Setting<Number> = Setting { name: "clean.kept", kind: days() };

/// Whether it counts how long somebody uses the screen today.
pub static USAGE_COUNT: Setting<Switch> = Setting { name: "screen_time.count", kind: Switch(false) };

/// After how many minutes without a break it reminds of one. 0 is never.
pub static USAGE_BREAK: Setting<Number> = Setting { name: "screen_time.break", kind: minutes(0) };

/// Whether somebody hears of a program that ends by itself. Else nothing is kept of it either.
pub static CRASHES: Setting<Switch> = Setting { name: "crashes.tell", kind: Switch(true) };
