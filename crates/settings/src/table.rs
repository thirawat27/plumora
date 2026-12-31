//! Every setting there is. One comes here together with what it changes, not before.

use crate::bars::Bars;
use crate::kinds::{Choice, Names, Number, Switch, Text};
use crate::lock::*;
use crate::manager::*;
use crate::notices::*;
use crate::rest::*;
use crate::sets::PROGRAM_SETS;
use crate::setting::{Named, Setting};

/// Light or dark.
pub static DARK: Setting<Switch> = Setting { name: "look.dark", kind: Switch(false) };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accent {
    Purple,
    Blue,
    Teal,
    Green,
    Orange,
    Pink,
    Gray,
}

/// The color of what is chosen, switched on or open.
pub static ACCENT: Setting<Choice<Accent>> = Setting {
    name: "look.accent",
    kind: Choice(&[
        ("purple", Accent::Purple),
        ("blue", Accent::Blue),
        ("teal", Accent::Teal),
        ("green", Accent::Green),
        ("orange", Accent::Orange),
        ("pink", Accent::Pink),
        ("gray", Accent::Gray),
    ]),
};

/// Whether what is behind the bar and the panels is blurred.
pub static BLUR: Setting<Switch> = Setting { name: "look.blur", kind: Switch(true) };

/// Lines and letters stand out more.
pub static CONTRAST: Setting<Switch> = Setting { name: "look.contrast", kind: Switch(false) };

/// Everything is at its place at once, and nothing glides there.
pub static STILL: Setting<Switch> = Setting { name: "look.still", kind: Switch(false) };

/// `Plumora`, `Sky`, a color such as `#6A57D5`, or a file with a picture.
pub static WALLPAPER: Setting<Text> = Setting { name: "look.wallpaper", kind: Text("Plumora") };

/// The theme of the icons of programs and files.
pub static ICONS: Setting<Text> = Setting { name: "look.icons", kind: Text("Plumora") };

/// Whether the files in the desktop folder are on the wallpaper.
pub static DESKTOP_ICONS: Setting<Switch> = Setting { name: "desktop.icons", kind: Switch(true) };

/// Whether a large clock is there as well.
pub static DESKTOP_CLOCK: Setting<Switch> = Setting { name: "desktop.clock", kind: Switch(false) };

/// How many of the things that somebody has copied are kept.
pub static CLIPS: Setting<Number> = Setting { name: "clipboard.most", kind: Number { usual: 25, least: 0, most: 100 } };

/// Which bars there are.
pub static BARS: Setting<Bars> = Setting { name: "bar.all", kind: Bars };

/// The programs that are always on a bar: the names of their .desktop files without the end, or `files`, `browser`,
/// `terminal`, `editor` and `store` for the one that is chosen for that.
pub static BAR_PROGRAMS: Setting<Names> =
    Setting { name: "bar.programs", kind: Names(&["files", "browser", "terminal", "editor", "store"]) };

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

/// How full the battery is, beside its sign.
pub static BAR_PERCENT: Setting<Switch> = Setting { name: "bar.percent", kind: Switch(true) };

/// The programs that the start menu shows first, by the same names as those on a bar.
pub static MENU_FAVORITES: Setting<Names> =
    Setting { name: "menu.favorites", kind: Names(&["browser", "files", "terminal", "editor", "store"]) };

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

/// The language of all programs, such as `th_TH.UTF-8`, from the next login on. `system` leaves it to the computer.
pub static LANGUAGE: Setting<Text> = Setting { name: "language.desktop", kind: Text("system") };

/// The one whose dates, numbers and money they write.
pub static FORMATS: Setting<Text> = Setting { name: "language.formats", kind: Text("system") };

/// When the screens are warmer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Night {
    Never,
    Hours,
    Always,
}

pub static NIGHT: Setting<Choice<Night>> = Setting {
    name: "screens.night",
    kind: Choice(&[("never", Night::Never), ("hours", Night::Hours), ("always", Night::Always)]),
};

/// The hours at which that begins and ends.
pub static NIGHT_FROM: Setting<Number> =
    Setting { name: "screens.night_from", kind: Number { usual: 19, least: 0, most: 23 } };
pub static NIGHT_UNTIL: Setting<Number> =
    Setting { name: "screens.night_until", kind: Number { usual: 6, least: 0, most: 23 } };

/// How warm they are then, in kelvins. The light of the day has 6500.
pub static NIGHT_WARMTH: Setting<Number> =
    Setting { name: "screens.night_warmth", kind: Number { usual: 4000, least: 1500, most: 6000 } };

pub static ALL: [&dyn Named; 91] = [
    &DARK,
    &ACCENT,
    &BLUR,
    &CONTRAST,
    &STILL,
    &CLIPS,
    &WALLPAPER,
    &ICONS,
    &DESKTOP_ICONS,
    &DESKTOP_CLOCK,
    &BARS,
    &BAR_PROGRAMS,
    &BAR_TITLES,
    &BAR_EVERYWHERE,
    &BAR_JOINS,
    &BAR_SECONDS,
    &BAR_DATE,
    &BAR_PERCENT,
    &MENU_FAVORITES,
    &PROGRAM_SETS,
    &HOURS,
    &LANGUAGE,
    &FORMATS,
    &GAP,
    &CORNERS,
    &SHADOWS,
    &FOLLOW,
    &RAISE,
    &SPACES,
    &TOP_LEFT,
    &TOP_RIGHT,
    &BOTTOM_LEFT,
    &BOTTOM_RIGHT,
    &KEYS,
    &SCREENS,
    &NIGHT,
    &NIGHT_FROM,
    &NIGHT_UNTIL,
    &NIGHT_WARMTH,
    &QUIET,
    &QUIET_HOURS,
    &QUIET_FROM,
    &QUIET_UNTIL,
    &NOTICE_CORNER,
    &NOTICE_SECONDS,
    &NOTICE_FULLSCREEN,
    &NOTICE_PROGRAMS,
    &LOCK_AFTER,
    &LOCK_GRACE,
    &LOCK_SLEEP,
    &LOCK_NOTICES,
    &SCREENS_OFF,
    &SLEEP_ON_BATTERY,
    &SLEEP_PLUGGED_IN,
    &SLEEP_DEEP,
    &LID,
    &POWER_BUTTON,
    &CLEAN_TRASH,
    &CLEAN_DOWNLOADS,
    &CLEAN_KEPT,
    &LAYOUTS,
    &CAPS,
    &REPEAT,
    &DELAY,
    &NUMBERS,
    &MOUSE_SPEED,
    &MOUSE_EVEN,
    &MOUSE_NATURAL,
    &MOUSE_LEFT_HANDED,
    &MOUSE_SCROLL,
    &MOUSE_MIDDLE,
    &TOUCHPAD_SPEED,
    &TOUCHPAD_NATURAL,
    &TOUCHPAD_LEFT_HANDED,
    &TOUCHPAD_SCROLL,
    &TOUCHPAD_TAP,
    &TOUCHPAD_DRAG,
    &TOUCHPAD_TYPING,
    &POINTER_SIZE,
    &POINTER_THEME,
    &KEEP_LAYOUT,
    &STICKY,
    &SLOW,
    &BOUNCE,
    &MOUSE_KEYS,
    &REST_CLICK,
    &MIDDLE_PASTE,
    &HIDE_POINTER,
    &REMEMBER,
    &TEARING,
    &SWITCHER,
];

pub fn called(name: &str) -> Option<&'static dyn Named> {
    ALL.into_iter().find(|setting| setting.name() == name)
}
