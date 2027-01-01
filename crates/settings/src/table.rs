//! Every setting there is. One comes here together with what it changes, not before.

use crate::alarms::{ALARM_LATER, ALARMS};
use crate::bars::Bars;
use crate::fingers::*;
use crate::folders::*;
use crate::kinds::{Choice, Names, Number, Switch, Text};
use crate::lock::*;
use crate::manager::*;
use crate::notices::*;
use crate::places::NETWORK_PLACES;
use crate::rest::*;
use crate::sets::PROGRAM_SETS;
use crate::setting::{Named, Setting};
use crate::shelf::SHELF_EDGE;
use crate::shots::*;
use crate::spaces::*;
use crate::things::DESKTOP_THINGS;
use crate::titles::*;
use crate::videos::*;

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

impl Accent {
    /// In light and in dark surroundings: red, green and blue. White can be read on all of them.
    pub fn colors(self) -> [u32; 2] {
        match self {
            Self::Purple => [0x6A57D5, 0x8576EA],
            Self::Blue => [0x2F6FE4, 0x5A8FEE],
            Self::Teal => [0x0E8080, 0x2F9C98],
            Self::Green => [0x2A8745, 0x48A062],
            Self::Orange => [0xC2560C, 0xD9742E],
            Self::Pink => [0xC4377A, 0xD95F98],
            Self::Gray => [0x5C6470, 0x848C99],
        }
    }
}

/// Whether what is behind the bar and the panels is blurred.
pub static BLUR: Setting<Switch> = Setting { name: "look.blur", kind: Switch(true) };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Simple {
    /// It is switched on when the pictures come too late, and somebody is told.
    Auto,
    On,
    Off,
}

/// Whether less is drawn, for slow computers: nothing is blurred, and what nobody uses goes sooner.
pub static SIMPLE: Setting<Choice<Simple>> =
    Setting { name: "look.simple", kind: Choice(&[("auto", Simple::Auto), ("on", Simple::On), ("off", Simple::Off)]) };

/// Lines and letters stand out more.
pub static CONTRAST: Setting<Switch> = Setting { name: "look.contrast", kind: Switch(false) };

/// A program reads aloud what is on the screen.
pub static READER: Setting<Switch> = Setting { name: "access.reader", kind: Switch(false) };

/// When there is a keyboard on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenKeys {
    /// It comes where somebody begins to write, but only on a tablet.
    Tablet,
    Always,
    /// Only when somebody asks for it.
    Never,
}

pub static SCREEN_KEYS: Setting<Choice<ScreenKeys>> = Setting {
    name: "access.screen_keys",
    kind: Choice(&[("tablet", ScreenKeys::Tablet), ("always", ScreenKeys::Always), ("never", ScreenKeys::Never)]),
};

/// Whether the computer is used with fingers and without a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tablet {
    /// As long as there is a screen for fingers and no keyboard.
    Auto,
    On,
    Off,
}

/// Then the buttons are larger, and a keyboard comes on the screen.
pub static TABLET: Setting<Choice<Tablet>> = Setting {
    name: "access.tablet",
    kind: Choice(&[("auto", Tablet::Auto), ("on", Tablet::On), ("off", Tablet::Off)]),
};

/// Everything is at its place at once, and nothing glides there.
pub static STILL: Setting<Switch> = Setting { name: "look.still", kind: Switch(false) };

/// `Plumora`, `Sky`, a color such as `#6A57D5`, or a file with a picture.
pub static WALLPAPER: Setting<Text> = Setting { name: "look.wallpaper", kind: Text("Plumora") };

/// The font of everything that the desktop writes.
pub static FONT: Setting<Text> = Setting { name: "look.font", kind: Text("Noto Sans") };

/// Whether programs of other toolkits, such as GTK and Qt, look like the desktop.
pub static GUESTS: Setting<Switch> = Setting { name: "look.programs", kind: Switch(true) };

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

/// The next event of the day in the place of the date.
pub static BAR_EVENT: Setting<Switch> = Setting { name: "bar.event", kind: Switch(false) };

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

/// Another calendar beside the usual one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecondCalendar {
    Nothing,
    Chinese,
    Thai,
    Islamic,
}

pub static SECOND_CALENDAR: Setting<Choice<SecondCalendar>> = Setting {
    name: "time.second_calendar",
    kind: Choice(&[
        ("none", SecondCalendar::Nothing),
        ("chinese", SecondCalendar::Chinese),
        ("thai", SecondCalendar::Thai),
        ("islamic", SecondCalendar::Islamic),
    ]),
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

pub static ALL: [&dyn Named; 163] = [
    &DARK,
    &ACCENT,
    &BLUR,
    &SIMPLE,
    &CONTRAST,
    &READER,
    &SCREEN_KEYS,
    &TABLET,
    &STILL,
    &CLIPS,
    &SHOT_FOLDER,
    &SHOT_POINTER,
    &SHOT_COPY,
    &VIDEO_FOLDER,
    &VIDEO_SOUND,
    &VIDEO_MICROPHONE,
    &VIDEO_POINTER,
    &VIDEO_RATE,
    &VIDEO_QUALITY,
    &VIDEO_SIZE,
    &VIDEO_FILES,
    &VIDEO_AFTER,
    &WALLPAPER,
    &ICONS,
    &FONT,
    &GUESTS,
    &DESKTOP_ICONS,
    &DESKTOP_CLOCK,
    &DESKTOP_THINGS,
    &SHELF_EDGE,
    &BARS,
    &BAR_PROGRAMS,
    &BAR_TITLES,
    &BAR_EVERYWHERE,
    &BAR_JOINS,
    &BAR_SECONDS,
    &BAR_DATE,
    &BAR_EVENT,
    &BAR_PERCENT,
    &MENU_FAVORITES,
    &PROGRAM_SETS,
    &NETWORK_PLACES,
    &HOURS,
    &SECOND_CALENDAR,
    &ALARMS,
    &ALARM_LATER,
    &LANGUAGE,
    &FORMATS,
    &GAP,
    &CORNERS,
    &SHADOWS,
    &FOLLOW,
    &RAISE,
    &PLACE,
    &DOUBLE_CLICK,
    &MIDDLE_CLICK,
    &RIGHT_CLICK,
    &WHEEL_ROLLS,
    &BUTTONS,
    &HIDE_BUTTON,
    &FILL_BUTTON,
    &OWN_SPACES,
    &SPACES,
    &SPACE_NAMES,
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
    &USAGE_COUNT,
    &USAGE_BREAK,
    &CRASHES,
    &QUIET,
    &QUIET_HOURS,
    &QUIET_FROM,
    &QUIET_UNTIL,
    &QUIET_SHOWN,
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
    &BEFORE_EVENTS,
    &AWAKE,
    &SOUND_EVENTS,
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
    &MOUSE_ANGLE,
    &TOUCHPAD_SPEED,
    &TOUCHPAD_NATURAL,
    &TOUCHPAD_LEFT_HANDED,
    &TOUCHPAD_SCROLL,
    &TOUCHPAD_TAP,
    &TOUCHPAD_DRAG,
    &TOUCHPAD_TYPING,
    &MOUSE_BUTTON,
    &MOUSE_BUTTON_LOCK,
    &TOUCHPAD_SCROLLS,
    &TOUCHPAD_CLICK,
    &TOUCHPAD_ORDER,
    &TOUCHPAD_LOCK,
    &TOUCHPAD_FINGERS,
    &TOUCHPAD_REST,
    &TOUCHPAD_EVEN,
    &PENS,
    &STICKY_SHIFT,
    &MOUSE_KEYS_SPEED,
    &HIDE_AFTER,
    &SWIPES[0][0],
    &SWIPES[0][1],
    &SWIPES[0][2],
    &SWIPES[0][3],
    &SWIPES[1][0],
    &SWIPES[1][1],
    &SWIPES[1][2],
    &SWIPES[1][3],
    &POINTER_SIZE,
    &POINTER_THEME,
    &KEEP_LAYOUT,
    &STICKY,
    &SLOW,
    &BOUNCE,
    &MOUSE_KEYS,
    &REST_CLICK,
    &ZOOM_STEP,
    &ZOOM_LENS,
    &ZOOM_SMOOTH,
    &MIDDLE_PASTE,
    &HIDE_POINTER,
    &REMEMBER,
    &TEARING,
    &SWITCHER,
    &FILES_LIST,
    &FILES_ORDER,
    &FILES_TURNED,
    &FILES_HIDDEN,
    &FILES_PREVIEW,
];

pub fn called(name: &str) -> Option<&'static dyn Named> {
    ALL.into_iter().find(|setting| setting.name() == name)
}
