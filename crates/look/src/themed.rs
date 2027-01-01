//! The theme as the settings want it.

use alovira::Theme;
use plumora_settings::{ACCENT, BLUR, CONTRAST, DARK, FONT, SIMPLE, STILL, Simple};

use crate::desktop::Desktop;
use crate::theme::theme;
use crate::widgets::said;

pub(crate) fn wants_blur(desktop: &Desktop) -> bool {
    desktop.settings.get(&BLUR) && desktop.settings.get(&SIMPLE) != Simple::On
}

pub(crate) fn theme_of(desktop: &Desktop, blurs: bool) -> Theme {
    let settings = &desktop.settings;
    let mut theme = theme(settings.get(&DARK), settings.get(&ACCENT), &settings.get(&FONT), blurs);
    theme.words = said(&desktop.words);
    theme.reduce_motion = settings.get(&STILL);
    theme.increase_contrast = settings.get(&CONTRAST);
    theme
}
