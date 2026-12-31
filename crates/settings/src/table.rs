//! Every setting there is. One comes here together with what it changes, not before.

use crate::kinds::{Choice, Switch};
use crate::setting::{Named, Setting};

/// Light or dark.
pub static DARK: Setting<Switch> = Setting { name: "look.dark", kind: Switch(false) };

/// Whether what is behind the bar and the panels is blurred.
pub static BLUR: Setting<Switch> = Setting { name: "look.blur", kind: Switch(true) };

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

pub static ALL: [&dyn Named; 5] = [&DARK, &BLUR, &BAR_SECONDS, &BAR_DATE, &HOURS];

pub fn called(name: &str) -> Option<&'static dyn Named> {
    ALL.into_iter().find(|setting| setting.name() == name)
}
