//! Every setting there is. One comes here together with what it changes, not before.

use crate::bars::Bars;
use crate::kinds::{Choice, Switch};
use crate::setting::{Named, Setting};

/// Light or dark.
pub static DARK: Setting<Switch> = Setting { name: "look.dark", kind: Switch(false) };

/// Whether what is behind the bar and the panels is blurred.
pub static BLUR: Setting<Switch> = Setting { name: "look.blur", kind: Switch(true) };

/// Which bars there are.
pub static BARS: Setting<Bars> = Setting { name: "bar.all", kind: Bars };

/// Whether the windows on a bar have their titles beside them, as long as there is room.
pub static BAR_TITLES: Setting<Switch> = Setting { name: "bar.titles", kind: Switch(false) };

/// Whether a bar shows the windows of all workspaces, or only those that its screen shows.
pub static BAR_EVERYWHERE: Setting<Switch> = Setting { name: "bar.everywhere", kind: Switch(true) };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joins {
    /// When there is no room for all.
    Full,
    Always,
    Never,
}

/// When all windows of a program become one button.
pub static BAR_JOINS: Setting<Choice<Joins>> = Setting {
    name: "bar.joins",
    kind: Choice(&[("full", Joins::Full), ("always", Joins::Always), ("never", Joins::Never)]),
};

pub static BAR_SECONDS: Setting<Switch> = Setting { name: "bar.seconds", kind: Switch(false) };

pub static BAR_DATE: Setting<Switch> = Setting { name: "bar.date", kind: Switch(true) };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hours {
    /// As in the language of the desktop.
    Usual,
    Twelve,
    TwentyFour,
}

pub static HOURS: Setting<Choice<Hours>> = Setting {
    name: "time.hours",
    kind: Choice(&[("usual", Hours::Usual), ("12", Hours::Twelve), ("24", Hours::TwentyFour)]),
};

pub static ALL: [&dyn Named; 9] =
    [&DARK, &BLUR, &BARS, &BAR_TITLES, &BAR_EVERYWHERE, &BAR_JOINS, &BAR_SECONDS, &BAR_DATE, &HOURS];

pub fn called(name: &str) -> Option<&'static dyn Named> {
    ALL.into_iter().find(|setting| setting.name() == name)
}
