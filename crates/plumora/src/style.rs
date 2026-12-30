//! What the person has made their own about the look, kept in ~/.config/plumora/style.

use crate::bars::{self, Bar, EDGES, HIDINGS, OwnBars, Parts, SCREENS};
use crate::dates;
use crate::look;
use crate::reactions::{self, GESTURES, Reaction};
use crate::setting::Place::{First, More};
use crate::setting::{self, About, Kind, Label, Limits, Setting, Then, settings};
use crate::shell::{Act, Page, keep, kept, read_wishes, run, write_wishes};
use crate::system::Hands;
use crate::system::frames::{self, CLICKS, MOVE_KEYS, SWITCHERS, WHEELS};
use crate::themes::{self, is_name};
use crate::words::Word;
use alovira::prelude::Color;
use std::path::{Path, PathBuf};

/// The colors to begin with; every other one can be chosen too.
pub const ACCENTS: [u32; 7] = [0x6A57D5, 0x2F6FE0, 0x0A7F83, 0x2C8547, 0xC2560C, 0xC83A74, 0x5C6170];
pub const POINTERS: [u32; 7] = [0xFF7A1D, 0xF0353D, 0xE0389A, 0x7A5CFF, 0x1E88F0, 0x1FBF75, 0xF5C211];
pub const GROUNDS: [u32; 7] = [0x2B2C35, 0x3A2E6E, 0x1F3A5F, 0x1F4D45, 0x6E3A2A, 0x8FA3B8, 0xEDE7DB];
pub const FONT: &str = "Noto Sans";
/// The theme of the pointers as the system has it, in the color of fire.
const POINTER_THEME: &str = "Plumora-Pointer";

/// How the windows arrange themselves, in the names that our labwc has: as the person puts them, each in
/// half of what is left, a large one with the others beside it, a row of which the screen shows a part,
/// and one at a time.
pub const TILINGS: [(&str, Label); 5] = [
    ("none", Label::Say(Word::Free)),
    ("halves", Label::Say(Word::Halves)),
    ("main", Label::Say(Word::MainAndSide)),
    ("row", Label::Say(Word::InRow)),
    ("one", Label::Say(Word::OneAtATime)),
];

/// The names that labwc has for the places of new windows.
pub const PLACES: [(&str, Label); 4] = [
    ("cascade", Label::Say(Word::Stepped)),
    ("center", Label::Say(Word::InMiddle)),
    ("automatic", Label::Say(Word::FreePlace)),
    ("cursor", Label::Say(Word::AtPointer)),
];

/// How large the icons on the desktop are, if there are any.
pub const ICONS: [(&str, Label); 4] = [
    ("hidden", Label::Say(Word::Hidden)),
    ("small", Label::Say(Word::Small)),
    ("medium", Label::Say(Word::Medium)),
    ("large", Label::Say(Word::Large)),
];

/// How the edges of letters are drawn, in the words of GNOME.
pub const SMOOTHINGS: [(&str, Label); 3] = [
    ("none", Label::Say(Word::Off)),
    ("grayscale", Label::Say(Word::InGray)),
    ("rgba", Label::Say(Word::InColors)),
];

/// How much letters give way to the pixels. There is a medium way too, which looks like the full one.
pub const HINTINGS: [(&str, Label); 3] = [
    ("none", Label::Say(Word::Off)),
    ("slight", Label::Say(Word::Slightly)),
    ("full", Label::Say(Word::Fully)),
];

/// The colors in a pixel from the left, or from above.
pub const SUBPIXELS: [(&str, Label); 4] = [
    ("rgb", Label::Sign("RGB \u{2192}")),
    ("bgr", Label::Sign("BGR \u{2192}")),
    ("vrgb", Label::Sign("RGB \u{2193}")),
    ("vbgr", Label::Sign("BGR \u{2193}")),
];

/// How the views come and go.
pub const MOVEMENTS: [(&str, Label); 3] = [
    ("calm", Label::Say(Word::Calm)),
    ("usual", Label::Say(Word::Usual)),
    ("lively", Label::Say(Word::Lively)),
];

/// How a picture gets as large as the screen. The first two had these names when there were no others.
pub const FITS: [(&str, Label); 6] = [
    ("no", Label::Say(Word::Fills)),
    ("yes", Label::Say(Word::Whole)),
    ("stretched", Label::Say(Word::Stretched)),
    ("middle", Label::Say(Word::InMiddle)),
    ("tiled", Label::Say(Word::Tiled)),
    ("across", Label::Say(Word::OverScreens)),
];

/// The ways from one color to another one.
pub const GRADIENTS: [(&str, Label); 6] = [
    ("none", Label::Say(Word::Off)),
    ("down", Label::Sign("\u{2193}")),
    ("right", Label::Sign("\u{2192}")),
    ("corner", Label::Sign("\u{2198}")),
    ("up", Label::Sign("\u{2197}")),
    ("round", Label::Sign("\u{25CE}")),
];

/// How large the icons of the start menu are.
pub const SIZES: [(&str, Label); 3] = [
    ("small", Label::Say(Word::Small)),
    ("medium", Label::Say(Word::Medium)),
    ("large", Label::Say(Word::Large)),
];

/// What is there before the lock asks for the password.
pub const SAVERS: [(&str, Label); 3] = [
    ("none", Label::Say(Word::Nothing)),
    ("clock", Label::Say(Word::LockClock)),
    ("pictures", Label::Say(Word::Pictures)),
];

/// The clock of the lock screen.
pub const LOCK_CLOCKS: [(&str, Label); 3] = [
    ("hidden", Label::Say(Word::Hidden)),
    ("digits", Label::Say(Word::Digits)),
    ("hands", Label::Say(Word::ClockHands)),
];

pub const CLOCK_SIZES: [(&str, Label); 3] = [
    ("small", Label::Say(Word::Small)),
    ("medium", Label::Say(Word::Medium)),
    ("large", Label::Say(Word::Large)),
];

/// What comes first among the files on the desktop, as in `desk::Order`.
pub const ORDERS: [(&str, Label); 4] = [
    ("name", Label::Say(Word::SortName)),
    ("kind", Label::Say(Word::SortKind)),
    ("size", Label::Say(Word::SortSize)),
    ("date", Label::Say(Word::BarDate)),
];

settings! {
    #[derive(Clone, Debug, Eq, PartialEq)]
    Style, LOOK;

    accent: u32 = ACCENTS[0] => "accent",
        own(
            |all, value| all.accent = read_color(value).unwrap_or(all.accent),
            |all| write_color(all.accent)
        ),
        Word::Accent, Act::Accent, [First(Page::Look)], Then::Accent;
    pointer: u32 = POINTERS[0] => "pointer",
        own(
            |all, value| all.pointer = read_color(value).unwrap_or(all.pointer),
            |all| write_color(all.pointer)
        ),
        Word::PointerColor, Act::PointerColor, [First(Page::Mouse)], Then::Windows;
    /// The radius of the corners of the windows.
    corners: u32 = 12 => "corners", number(0..=24, " px"),
        Word::Corners, Act::Corners, [More(Page::Look)], Then::Windows;
    /// How solid the bar and the panels are, in percent.
    solid: u32 = 72 => "solid", number(40..=100, "%"),
        Word::Solid, Act::Solid, [More(Page::Look), More(Page::Bar)], Then::Nothing;
    font: String = FONT.to_string() => "font",
        own(|all, value| if is_font(value) { all.font = value.to_string() }, |all| all.font.clone()),
        Word::Font, Act::Font, [First(Page::Look)], Then::Windows;
    /// Whether the large clock stands on the desktop.
    clock: bool = true => "clock", switch,
        Word::DeskClock, Act::DeskClock, [First(Page::Desk)], Then::Nothing;
    /// Whether its letters have an edge, in the color that fits what is behind them.
    outline: bool = true => "outline", switch,
        Word::Outline, Act::Outline, [More(Page::Desk)], Then::Nothing;
    /// The icons on the desktop: a place in `ICONS`.
    icons: usize = 2 => "icons", choice(ICONS),
        Word::DeskIcons, Act::Icons, [First(Page::Desk)], Then::Icons;
    /// Whether the program of Xfce shows them, as it did before Plumora had its own.
    old_icons: bool = false => "old-icons", switch,
        Word::OldIcons, Act::OldIcons, [More(Page::Desk)], Then::Icons;
    /// In which order the files on the desktop come: a place in `ORDERS`.
    icon_order: usize = 0 => "icon-order", choice(ORDERS),
        Word::SortBy, Act::IconOrder, [More(Page::Desk)], Then::Nothing;
    /// Whether they always stand in this order, and nobody moves them.
    icons_sorted: bool = false => "icons-sorted", switch,
        Word::KeepSorted, Act::IconsSorted, [More(Page::Desk)], Then::Nothing;
    /// The name of the screen with the icons. Without it that is the first one.
    icon_screen: String = String::new() => "icon-screen",
        own(
            |all, value| all.icon_screen = value.replace(char::is_control, ""),
            |all| all.icon_screen.clone()
        ),
        Word::IconScreen, Act::IconScreen, [More(Page::Desk)], Then::Nothing;
    icon_home: bool = true => "icon-home", switch,
        Word::HomeFolder, Act::IconHome, [More(Page::Desk)], Then::Nothing;
    icon_trash: bool = true => "icon-trash", switch,
        Word::Trash, Act::IconTrash, [More(Page::Desk)], Then::Nothing;
    icon_drives: bool = true => "icon-drives", switch,
        Word::DrivesOnDesk, Act::IconDrives, [More(Page::Desk)], Then::Nothing;
    icon_computer: bool = false => "icon-computer", switch,
        Word::Computer, Act::IconComputer, [More(Page::Desk)], Then::Nothing;
    icon_network: bool = false => "icon-network", switch,
        Word::Network, Act::IconNetwork, [More(Page::Desk)], Then::Nothing;
    /// For the names of the windows. Without one they have that of the interface.
    font_title: String = String::new() => "font-title",
        own(
            |all, value| if value.is_empty() || is_font(value) { all.font_title = value.to_string() },
            |all| all.font_title.clone()
        ),
        Word::TitleFont, Act::TitleFont, [More(Page::Look)], Then::Windows;
    font_document: String = FONT.to_string() => "font-document",
        own(
            |all, value| if is_font(value) { all.font_document = value.to_string() },
            |all| all.font_document.clone()
        ),
        Word::DocumentFont, Act::DocumentFont, [More(Page::Look)], Then::Letters;
    font_code: String = look::CODE_FONT.to_string() => "font-code",
        own(
            |all, value| if is_font(value) { all.font_code = value.to_string() },
            |all| all.font_code.clone()
        ),
        Word::CodeFont, Act::CodeFont, [More(Page::Look)], Then::Letters;
    /// Places in `SMOOTHINGS`, `HINTINGS` and `SUBPIXELS`.
    smoothing: usize = 1 => "smoothing", choice(SMOOTHINGS),
        Word::Smoothing, Act::Smoothing, [More(Page::Look)], Then::Letters;
    hinting: usize = 1 => "hinting", choice(HINTINGS),
        Word::Hinting, Act::Hinting, [More(Page::Look)], Then::Letters;
    subpixels: usize = 0 => "subpixels", choice(SUBPIXELS),
        Word::Subpixels, Act::Subpixels, [More(Page::Look)], Then::Letters;
    /// Themes that others have made, by the names of their folders. Without a name it is ours.
    icon_theme: String = String::new() => "icon-theme",
        own(
            |all, value| if value.is_empty() || is_name(value) { all.icon_theme = value.to_string() },
            |all| all.icon_theme.clone()
        ),
        Word::IconTheme, Act::IconTheme, [First(Page::Look)], Then::Themes;
    program_theme: String = String::new() => "program-theme",
        own(
            |all, value| if value.is_empty() || is_name(value) { all.program_theme = value.to_string() },
            |all| all.program_theme.clone()
        ),
        Word::ProgramTheme, Act::ProgramTheme, [First(Page::Look)], Then::Themes;
    pointer_theme: String = String::new() => "pointer-theme",
        own(
            |all, value| if value.is_empty() || is_name(value) { all.pointer_theme = value.to_string() },
            |all| all.pointer_theme.clone()
        ),
        Word::PointerTheme, Act::PointerTheme, [First(Page::Mouse)], Then::Windows;
    /// How the views come and go: a place in `MOVEMENTS`, and how fast, in percent.
    movement: usize = 1 => "movement", choice(MOVEMENTS),
        Word::Movement, Act::Movement, [More(Page::Look)], Then::Nothing;
    movement_speed: u32 = 100 => "movement-speed", number(50..=200, "%"),
        Word::MovementSpeed, Act::MovementSpeed, [More(Page::Look)], Then::Nothing;
    /// From the color in the place of a picture to a second one: a place in `GRADIENTS`.
    gradient: usize = 0 => "gradient", choice(GRADIENTS),
        Word::Gradient, Act::Gradient, [First(Page::Desk)], Then::Paper;
    ground_end: u32 = GROUNDS[1] => "ground-end",
        own(
            |all, value| all.ground_end = read_color(value).unwrap_or(all.ground_end),
            |all| write_color(all.ground_end)
        ),
        Word::SecondColor, Act::GroundEnd, [First(Page::Desk)], Then::Paper;
    /// Whether the next picture is any one of the folder.
    shuffle: bool = false => "shuffle", switch,
        Word::Shuffle, Act::Shuffle, [More(Page::Desk)], Then::Nothing;
    /// What takes the place of the wallpaper in the evening.
    picture_evening: Option<PathBuf> = None => "picture-evening",
        own(
            |all, value| all.picture_evening = (!value.is_empty()).then(|| PathBuf::from(value)),
            |all| all.picture_evening.as_ref().map(|path| path.display().to_string()).unwrap_or_default()
        ),
        Word::EveningPicture, Act::EveningPicture, [More(Page::Desk)], Then::Paper;
    /// The screens with a wallpaper of their own.
    pictures: Pictures = Pictures::default() => "pictures",
        own(|all, value| all.pictures = Pictures::read(value), |all| all.pictures.text()),
        Word::OnScreen, Act::OnScreen, [First(Page::Desk)], Then::Paper;
    /// Whether mako shows the messages of programs, as it did before Plumora had its own.
    old_messages: bool = false => "old-messages", switch,
        Word::OldMessages, Act::OldMessages, [More(Page::Notifications)], Then::Nothing;
    /// Whether the icons on the bar have the number of new messages, and what else their programs put there.
    message_counts: bool = true => "message-counts", switch,
        Word::MessageCounts, Act::MessageCounts, [First(Page::Notifications), More(Page::Bar)], Then::Nothing;
    /// Whether messages only wait in the list between two times, which are minutes of the day.
    quiet_timed: bool = false => "quiet-timed", switch,
        Word::QuietTimed, Act::QuietTimed, [First(Page::Notifications)], Then::Nothing;
    quiet_from: u32 = 1320 => "quiet-from", number(0..=1439, ""),
        Word::QuietFrom, Act::QuietFrom, [More(Page::Notifications)], Then::Nothing;
    quiet_to: u32 = 420 => "quiet-to", number(0..=1439, ""),
        Word::QuietTo, Act::QuietTo, [More(Page::Notifications)], Then::Nothing;
    /// Whether they do so while others see the screen, and while a program fills it.
    quiet_shared: bool = true => "quiet-shared", switch,
        Word::QuietShared, Act::QuietShared, [First(Page::Notifications)], Then::Nothing;
    quiet_full: bool = true => "quiet-full", switch,
        Word::QuietFull, Act::QuietFull, [First(Page::Notifications)], Then::Nothing;
    /// Whether the sound can become louder than what was recorded.
    louder: bool = false => "louder", switch,
        Word::BeyondFull, Act::Louder, [First(Page::Sound)], Then::Nothing;
    /// How many seconds there are to think again before the session ends. 0 is at once.
    leave_time: u32 = 10 => "leave-time", number(0..=60, " s"),
        Word::LeaveTime, Act::LeaveTime, [First(Page::Power)], Then::Nothing;
    /// Whether a day has twice twelve hours.
    half_days: bool = false => "half-days", switch,
        Word::HalfDays, Act::HalfDays, [First(Page::Time)], Then::Nothing;
    /// How the windows arrange themselves: a place in `TILINGS`.
    tiling: usize = 0 => "tiling", choice(TILINGS),
        Word::Arranged, Act::Tiling, [First(Page::Windows)], Then::Windows;
    /// Between windows, and between them and the edge of the screen.
    gap: u32 = 8 => "gap", number(0..=40, " px"),
        Word::Gap, Act::Gap, [More(Page::Windows)], Then::Windows;
    /// How solid the windows are that nobody works with, in percent.
    others: u32 = 100 => "others", number(30..=100, "%"),
        Word::Others, Act::Others, [More(Page::Windows)], Then::Windows;
    /// The width of the frame in the color of the accent around the window that is worked with.
    frame: u32 = 0 => "frame", number(0..=6, " px"),
        Word::Frame, Act::Frame, [More(Page::Windows)], Then::Windows;
    /// How many workspaces there are.
    spaces: u32 = 4 => "spaces", number(1..=9, ""),
        Word::Workspaces, Act::Spaces, [First(Page::Spaces)], Then::Windows;
    /// Whether every screen has workspaces of its own.
    screens: bool = true => "screens", switch,
        Word::EachScreen, Act::EachScreen, [First(Page::Spaces)], Then::Windows;
    /// Whether `gestures` do anything.
    swipe: bool = true => "swipe", switch,
        Word::Gestures, Act::Swipe, [First(Page::Gestures)], Then::Windows;
    /// Whether the screens may draw as often as a game or a video has pictures.
    variable_rate: bool = false => "variable-rate", switch,
        Word::VariableRate, Act::VariableRate, [More(Page::Display)], Then::Windows;
    /// Whether the wallpaper shines through the bar and the panels like through frosted glass, or
    /// everything behind them as it is.
    frosted: bool = true => "frosted", switch,
        Word::Frosted, Act::Frosted, [More(Page::Look)], Then::Nothing;
    /// Whether the accent follows the picture of the wallpaper.
    accent_of_picture: bool = false => "accent-of-picture", switch,
        Word::AccentOfPicture, Act::AccentOfPicture, [First(Page::Look)], Then::FollowPicture;
    /// Whether `corner_actions` do anything.
    hot_corner: bool = false => "hot-corner", switch,
        Word::HotCorners, Act::HotCorner, [First(Page::Gestures)], Then::Windows;
    /// Whether a program that fills the screen may show a picture before the last one is over.
    games: bool = false => "games", switch,
        Word::Games, Act::Games, [More(Page::Windows)], Then::Windows;
    /// Whether the programs of the last session come back after the login.
    reopen: bool = false => "reopen", switch,
        Word::Reopen, Act::Reopen, [First(Page::Apps)], Then::Programs;
    /// One color in the place of every picture.
    ground: Option<u32> = None => "ground",
        own(|all, value| all.ground = read_color(value), |all| all.ground.map(write_color).unwrap_or_default()),
        Word::GroundColor, Act::Ground, [First(Page::Desk)], Then::Paper;
    /// How much darker the wallpaper is, in percent.
    dim: u32 = 0 => "dim", number(0..=80, "%"),
        Word::Darker, Act::Dim, [More(Page::Desk)], Then::Paper;
    /// How a picture gets as large as the screen: a place in `FITS`.
    fit: usize = 0 => "whole", choice(FITS),
        Word::PictureFit, Act::Fit, [First(Page::Desk)], Then::Paper;
    /// After how many minutes the next picture of the folder comes. 0 is never.
    change: u32 = 0 => "change", number(0..=1440, " min"),
        Word::ChangeAfter, Act::Change, [More(Page::Desk)], Then::NextPicture;
    /// How warm the light of the night is, in kelvin.
    warmth: u32 = 3800 => "warmth", number(2500..=5500, " K"),
        Word::Warmth, Act::Warmth, [More(Page::Display)], Then::Light;
    /// Whether that light comes in the evening.
    warm_evening: bool = false => "warm-evening", switch,
        Word::WarmEvening, Act::WarmEvening, [First(Page::Display)], Then::Evening;
    /// Whether the dark look comes in the evening.
    dark_evening: bool = false => "dark-evening", switch,
        Word::DarkEvening, Act::DarkEvening, [First(Page::Look)], Then::Evening;
    /// The edge of the bar: a place in `EDGES`.
    bar_above: usize = 0 => "bar-above", choice(EDGES),
        Word::BarPlace, Act::BarPlace, [First(Page::Bar)], Then::Nothing;
    /// Whether the bar has the programs in the middle.
    bar_middle: bool = false => "bar-middle", either((false, Word::AtStart), (true, Word::InMiddle)),
        Word::BarApps, Act::BarApps, [More(Page::Bar)], Then::Nothing;
    /// When the bar goes away: a place in `HIDINGS`.
    bar_hides: usize = 0 => "bar-hides", choice(HIDINGS),
        Word::BarHides, Act::BarHides, [First(Page::Bar)], Then::Nothing;
    /// What the bar shows: the names of the windows, the date, and how full the battery is.
    bar_names: bool = true => "bar-names", switch,
        Word::BarNames, Act::BarNames, [More(Page::Bar)], Then::Nothing;
    bar_date: bool = true => "bar-date", switch,
        Word::BarDate, Act::BarDate, [First(Page::Bar)], Then::Nothing;
    bar_percent: bool = true => "bar-percent", switch,
        Word::BarPercent, Act::BarPercent, [More(Page::Bar)], Then::Nothing;
    /// Whether the bar shows the signs of programs that run in the background.
    tray: bool = true => "tray", switch,
        Word::Tray, Act::Tray, [First(Page::Bar)], Then::Nothing;
    /// Which of them are always on the bar, or always behind the arrow, by the names of their programs.
    tray_signs: Vec<(String, bool)> = Vec::new() => "tray-signs",
        own(|all, value| all.tray_signs = read_wishes(value), |all| write_wishes(&all.tray_signs)),
        Word::TraySigns, Act::TraySigns, [First(Page::Bar)], Then::Nothing;
    /// The size of the start menu, how many programs stand side by side in it, and how large their icons
    /// are: a place in `SIZES`.
    menu_width: u32 = 620 => "menu-width", number(480..=1000, " px"),
        Word::MenuWidth, Act::MenuWidth, [First(Page::Bar)], Then::Nothing;
    menu_height: u32 = 500 => "menu-height", number(380..=900, " px"),
        Word::MenuHeight, Act::MenuHeight, [First(Page::Bar)], Then::Nothing;
    menu_columns: u32 = 2 => "menu-columns", number(1..=4, ""),
        Word::MenuColumns, Act::MenuColumns, [More(Page::Bar)], Then::Nothing;
    menu_icons: usize = 1 => "menu-icons", choice(SIZES),
        Word::MenuIcons, Act::MenuIcons, [First(Page::Bar)], Then::Nothing;
    /// Whether what is used most stands before what comes first in a dictionary.
    menu_often: bool = false => "menu-often", switch,
        Word::MenuOften, Act::MenuOften, [More(Page::Bar)], Then::Nothing;
    /// What the start menu has beside all programs.
    menu_favorites: bool = true => "menu-favorites", switch,
        Word::MenuFavorites, Act::MenuFavorites, [More(Page::Bar)], Then::Nothing;
    menu_groups: bool = true => "menu-categories", switch,
        Word::MenuGroups, Act::MenuGroups, [More(Page::Bar)], Then::Nothing;
    menu_places: bool = true => "menu-places", switch,
        Word::MenuPlaces, Act::MenuPlaces, [More(Page::Bar)], Then::Nothing;
    menu_recent: bool = true => "menu-recent", switch,
        Word::MenuRecent, Act::MenuRecent, [More(Page::Bar)], Then::Nothing;
    /// Whether the windows have their buttons at the left.
    buttons_left: bool = false => "buttons-left", either((true, Word::AtLeft), (false, Word::AtRight)),
        Word::Buttons, Act::Buttons, [First(Page::Titles)], Then::Windows;
    shadows: bool = true => "shadows", switch,
        Word::Shadows, Act::Shadows, [More(Page::Windows)], Then::Windows;
    /// Whether a window fills a half when it is dragged to an edge.
    snap: bool = true => "snap", switch,
        Word::SnapEdge, Act::Snap, [First(Page::Windows)], Then::Windows;
    /// Whether the keyboard belongs to the window below the pointer.
    follow: bool = false => "follow", switch,
        Word::FollowMouse, Act::Follow, [More(Page::Windows)], Then::Windows;
    /// Where a new window comes: a place in `PLACES`.
    place: usize = 0 => "place", choice(PLACES),
        Word::NewPlace, Act::NewPlace, [More(Page::Windows)], Then::Windows;
    /// How the date is written on the desktop: a form of `dates`.
    date: String = dates::FULL.to_string() => "date",
        own(|all, value| if is_form(value) { all.date = value.to_string() }, |all| all.date.clone()),
        Word::DateForm, Act::DateForm, [First(Page::Time)], Then::Nothing;
    /// The same on the bar.
    bar_form: String = dates::FULL.to_string() => "bar-form",
        own(|all, value| if is_form(value) { all.bar_form = value.to_string() }, |all| all.bar_form.clone()),
        Word::BarForm, Act::BarForm, [More(Page::Bar), First(Page::Time)], Then::Nothing;
    /// Whether the clock on the bar shows seconds.
    seconds: bool = false => "seconds", switch,
        Word::Seconds, Act::Seconds, [More(Page::Bar), More(Page::Time)], Then::Nothing;
    /// Whether the calendar shows the numbers of the weeks.
    weeks: bool = false => "weeks", switch,
        Word::WeekNumbers, Act::WeekNumbers, [More(Page::Time)], Then::Nothing;
    /// The day on which weeks start, from Monday; without one it is that of the language.
    week_start: Option<usize> = None => "week-start",
        own(
            |all, value| all.week_start = value.parse().ok().filter(|day| *day < 7),
            |all| all.week_start.map(|day| day.to_string()).unwrap_or_default()
        ),
        Word::WeekStart, Act::WeekStart, [More(Page::Time)], Then::Calendar;
    /// Whether years are counted since Christ where they usually are since the Buddha.
    since_christ: bool = false => "since-christ",
        own(
            |all, value| all.since_christ = value == "yes",
            |all| if all.since_christ { "yes" } else { "no" }.to_string()
        ),
        Word::YearCount, Act::YearCount, [More(Page::Time)], Then::Calendar;
    /// Whether the picture turns with a computer that is held in another way.
    turns: bool = true => "turns", switch,
        Word::TurnsItself, Act::TurnsItself, [First(Page::Display)], Then::Devices;
    /// Whether the screen becomes darker in a dark room.
    dims: bool = false => "light-of-room", switch,
        Word::LightOfRoom, Act::LightOfRoom, [First(Page::Display)], Then::Devices;
    /// Whether a message comes before an appointment, and so many minutes before it.
    remind: bool = true => "reminders", switch,
        Word::Reminders, Act::Reminders, [First(Page::Calendar)], Then::Nothing;
    remind_before: u32 = 10 => "remind-before", number(0..=120, " min"),
        Word::RemindBefore, Act::RemindBefore, [First(Page::Calendar)], Then::Nothing;
    /// A picture in the place of our wallpaper.
    picture: Option<PathBuf> = None => "picture",
        own(
            |all, value| all.picture = (!value.is_empty()).then(|| PathBuf::from(value)),
            |all| all.picture.as_ref().map(|path| path.display().to_string()).unwrap_or_default()
        ),
        Word::Wallpaper, Act::Picture, [First(Page::Desk)], Then::Paper;
    /// The buttons on the title of a window, in the words of labwc. Without any it is as `buttons_left` says.
    title_buttons: String = String::new() => "title-buttons",
        own(
            |all, value| all.title_buttons = frames::read_sides(value).map(|sides| frames::write_sides(&sides)).unwrap_or_default(),
            |all| all.title_buttons.clone()
        ),
        Word::ButtonOrder, Act::TitleButtons, [First(Page::Titles)], Then::Windows;
    /// What a click on the title does: places in `CLICKS`, and in `WHEELS`.
    title_double: usize = 1 => "title-double", choice(CLICKS),
        Word::DoubleOnTitle, Act::DoubleOnTitle, [First(Page::Titles)], Then::Windows;
    title_middle: usize = 0 => "title-middle", choice(CLICKS),
        Word::MiddleOnTitle, Act::MiddleOnTitle, [First(Page::Titles)], Then::Windows;
    title_right: usize = 7 => "title-right", choice(CLICKS),
        Word::RightOnTitle, Act::RightOnTitle, [First(Page::Titles)], Then::Windows;
    title_wheel: usize = 2 => "title-wheel", choice(WHEELS),
        Word::WheelOnTitle, Act::WheelOnTitle, [First(Page::Titles)], Then::Windows;
    /// The key with which the mouse takes a window anywhere: a place in `MOVE_KEYS`.
    move_key: usize = 0 => "move-key", choice(MOVE_KEYS),
        Word::MoveKey, Act::MoveKey, [First(Page::Titles)], Then::Windows;
    /// How far from a window its edge can still be taken.
    grip: u32 = 8 => "grip", number(1..=40, " px"),
        Word::Grip, Act::Grip, [First(Page::Titles)], Then::Windows;
    /// Whether only the person decides which window is worked with.
    keep_focus: bool = false => "keep-focus", switch,
        Word::KeepFocus, Act::KeepFocus, [First(Page::Windows)], Then::Windows;
    /// How Alt+Tab shows the windows: a place in `SWITCHERS`. Then which ones, and after how many
    /// thousandths of a second.
    switcher: usize = 0 => "switcher", choice(SWITCHERS),
        Word::Switcher, Act::Switcher, [First(Page::Windows)], Then::Windows;
    switch_all: bool = false => "switch-all", switch,
        Word::SwitchAll, Act::SwitchAll, [More(Page::Windows)], Then::Windows;
    switch_here: bool = false => "switch-here", switch,
        Word::SwitchHere, Act::SwitchHere, [More(Page::Windows)], Then::Windows;
    switch_delay: u32 = 0 => "switch-delay", number(0..=1000, " ms"),
        Word::SwitchDelay, Act::SwitchDelay, [More(Page::Windows)], Then::Windows;
    /// Whether the bar leaves out the windows of other workspaces.
    bar_here: bool = false => "bar-here", switch,
        Word::BarHere, Act::BarHere, [First(Page::Spaces), More(Page::Bar)], Then::Nothing;
    /// The names of the workspaces. One without a name has its number.
    space_names: Vec<String> = Vec::new() => "space-names",
        own(
            |all, value| all.space_names = space_names(value.split(BETWEEN_NAMES)),
            |all| space_names(all.space_names.iter().map(String::as_str)).join("|")
        ),
        Word::SpaceNames, Act::SpaceName(0), [First(Page::Spaces)], Then::Windows;
    /// Whether the first workspace comes after the last one.
    round: bool = true => "round", switch,
        Word::Round, Act::Round, [First(Page::Spaces)], Then::Windows;
    /// Whether a window that is held at the side of the screen turns to the next workspace.
    turn: bool = false => "turn", switch,
        Word::Turn, Act::TurnSpace, [First(Page::Spaces)], Then::Windows;
    /// What the corners of the screen do, in the order of `CORNERS`, and after how many thousandths of a
    /// second.
    corner_actions: [Reaction; 4] = reactions::usual_corners() => "corner-actions",
        own(|all, value| all.corner_actions = reactions::read(value), |all| reactions::write(&all.corner_actions)),
        Word::CornerActions, Act::Corner(0), [First(Page::Gestures)], Then::Windows;
    corner_delay: u32 = 0 => "corner-delay", number(0..=2000, 0..=1000, " ms"),
        Word::CornerDelay, Act::CornerDelay, [More(Page::Gestures)], Then::Windows;
    /// What the fingers on the touchpad do: all of `WAYS` for each of `FINGERS`.
    gestures: [Reaction; GESTURES] = reactions::usual_gestures() => "gestures",
        own(|all, value| all.gestures = reactions::read(value), |all| reactions::write(&all.gestures)),
        Word::GestureActions, Act::Gesture(0), [First(Page::Gestures)], Then::Windows;
    /// What a finger does that comes from an edge of the touchscreen, in the order of `EDGES`.
    touch_edges: [Reaction; 4] = Default::default() => "touch-edges",
        own(|all, value| all.touch_edges = reactions::read(value), |all| reactions::write(&all.touch_edges)),
        Word::TouchEdges, Act::TouchEdge(0), [More(Page::Gestures)], Then::Windows;
    /// How high the bar is, or how wide at the side, and what stands on it.
    bar_size: u32 = bars::USUAL_SIZE => "bar-size", number(bars::SMALLEST..=bars::LARGEST, " px"),
        Word::BarSize, Act::BarSize, [First(Page::Bar)], Then::Nothing;
    bar_parts: Parts = Parts::default() => "bar-parts",
        own(|all, value| all.bar_parts = Parts::read(value), |all| all.bar_parts.text()),
        Word::ArrangeBar, Act::BarParts, [First(Page::BarParts)], Then::Nothing;
    /// Which screens have the bars: a place in `SCREENS`.
    bar_screens: usize = 0 => "bar-screens", choice(SCREENS),
        Word::BarScreens, Act::BarScreens, [First(Page::BarParts)], Then::Nothing;
    /// Those beside the first one, and those of single screens in the place of all these.
    more_bars: Vec<Bar> = Vec::new() => "more-bars",
        own(|all, value| all.more_bars = bars::read_bars(value), |all| bars::write_bars(&all.more_bars)),
        Word::MoreBars, Act::MoreBars, [First(Page::BarParts)], Then::Nothing;
    own_bars: OwnBars = Vec::new() => "own-bars",
        own(
            |all, value| all.own_bars = bars::read_own_bars(value),
            |all| bars::write_own_bars(&all.own_bars)
        ),
        Word::OwnBars, Act::OwnBars, [First(Page::BarParts)], Then::Nothing;
    /// Whether screens that can do it get HDR. `plumora-session` reads this too: only Vulkan draws it.
    hdr: bool = false => "hdr", switch,
        Word::Hdr, Act::Hdr, [More(Page::Display)], Then::Windows;
    /// What the lock shows until somebody comes: a place in `SAVERS`.
    lock_saver: usize = 0 => "lock-saver", choice(SAVERS),
        Word::Saver, Act::Saver, [First(Page::Lock)], Then::Nothing;
    /// Where its pictures are. Without a folder it is that of the person for pictures.
    lock_folder: Option<PathBuf> = None => "lock-folder",
        own(
            |all, value| all.lock_folder = Some(PathBuf::from(value)).filter(|path| path.is_absolute()),
            |all| all.lock_folder.as_ref().map(|path| path.display().to_string()).unwrap_or_default()
        ),
        Word::SaverFolder, Act::SaverFolder, [First(Page::Lock)], Then::Nothing;
    /// For so many seconds it opens without a password.
    lock_grace: u32 = 5 => "lock-grace", number(0..=600, 0..=60, " s"),
        Word::Grace, Act::Grace, [First(Page::Lock)], Then::Nothing;
    /// A place in `LOCK_CLOCKS`, and one in `CLOCK_SIZES`.
    lock_clock: usize = 1 => "lock-clock", choice(LOCK_CLOCKS),
        Word::LockClock, Act::LockClock, [First(Page::Lock)], Then::Nothing;
    lock_size: usize = 1 => "lock-clock-size", choice(CLOCK_SIZES),
        Word::ClockSize, Act::ClockSize, [First(Page::Lock)], Then::Nothing;
    lock_seconds: bool = false => "lock-seconds", switch,
        Word::LockSeconds, Act::LockSeconds, [More(Page::Lock)], Then::Nothing;
    lock_date: bool = true => "lock-date", switch,
        Word::LockDate, Act::LockDate, [More(Page::Lock)], Then::Nothing;
    /// What others can read there.
    lock_note: String = String::new() => "lock-note",
        own(|all, value| if is_note(value) { all.lock_note = value.to_string() }, |all| all.lock_note.clone()),
        Word::LockNote, Act::LockNote, [First(Page::Lock)], Then::Nothing;
    /// Whether the wallpaper is blurred there.
    lock_blurred: bool = true => "lock-blurred", switch,
        Word::LockBlurred, Act::LockBlurred, [First(Page::Lock)], Then::Nothing;
    lock_music: bool = true => "lock-music", switch,
        Word::LockMusic, Act::LockMusic, [First(Page::Lock)], Then::Nothing;
    lock_missed: bool = true => "lock-messages", switch,
        Word::LockMissed, Act::LockMissed, [First(Page::Lock)], Then::Nothing;
    /// Whether everybody can put the computer to sleep there, or end it.
    lock_ways: bool = true => "lock-buttons", switch,
        Word::LockWays, Act::LockWays, [First(Page::Lock)], Then::Nothing;
    /// Whether gtklock locks the screen, as it did before Plumora could.
    old_lock: bool = false => "old-lock", switch,
        Word::OldLock, Act::OldLock, [More(Page::Lock)], Then::Nothing;
}

/// The pictures of single screens, by the names of these. One without a path is our wallpaper.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Pictures(Vec<(String, PathBuf)>);

/// Between two of them in the file. A path never needs it.
const NEXT: &str = "//";

impl Pictures {
    fn read(text: &str) -> Self {
        let mut all = Self::default();
        for (screen, path) in text.split(NEXT).filter_map(|part| part.split_once(':')) {
            all.set(screen, Some(Path::new(path)));
        }
        all
    }

    fn text(&self) -> String {
        let parts = self.0.iter().map(|(screen, path)| format!("{screen}:{}", path.display()));
        parts.collect::<Vec<_>>().join(NEXT)
    }

    pub fn of(&self, screen: &str) -> Option<&Path> {
        self.0.iter().find(|(known, _)| known == screen).map(|(_, path)| path.as_path())
    }

    /// Gives a screen a picture of its own, or takes that away.
    pub fn set(&mut self, screen: &str, picture: Option<&Path>) {
        let is_name =
            !screen.is_empty() && !screen.contains(['/', ':']) && !screen.contains(char::is_control);
        // Built from its parts, the path has no two slashes side by side.
        let path = picture.map(|path| path.components().collect::<PathBuf>());
        let is_path = |path: &PathBuf| path.as_os_str().is_empty() || path.is_absolute();
        self.0.retain(|(known, _)| known != screen);
        self.0.extend(path.filter(|path| is_name && is_path(path)).map(|path| (screen.to_string(), path)));
        self.0.sort_unstable();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.0.iter().map(|(_, path)| path.as_path()).filter(|path| !path.as_os_str().is_empty())
    }
}

/// `#2f6fe0`, also without the sign or in the short form `#26e`.
pub fn read_color(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('#');
    if !text.bytes().all(|letter| letter.is_ascii_hexdigit()) {
        return None;
    }
    match text.len() {
        3 => text.chars().try_fold(0, |all, letter| Some((all << 8) | (letter.to_digit(16)? * 17))),
        6 => u32::from_str_radix(text, 16).ok(),
        _ => None,
    }
}

pub fn write_color(color: u32) -> String {
    format!("#{color:06x}")
}

pub fn to_hex(color: Color) -> u32 {
    [color.r, color.g, color.b].iter().fold(0, |all, part| (all << 8) | (part * 255.0).round() as u32)
}

impl Style {
    pub fn read() -> Self {
        Self::from_text(&kept("style").unwrap_or_default())
    }

    fn from_text(text: &str) -> Self {
        setting::from_text(LOOK, text)
    }

    /// With another value for one of them, if that is possible.
    pub fn with(&self, name: &str, value: &str) -> Option<Self> {
        setting::with(LOOK, self, name, value)
    }

    pub fn text(&self) -> String {
        setting::text(LOOK, self)
    }

    pub fn keep(&self) {
        keep("style", &self.text());
    }

    /// The accent on a light or a dark ground.
    pub fn accent(&self, dark: bool) -> Color {
        match (self.accent, dark) {
            (color, false) => Color::hex(color),
            (color, true) if color == ACCENTS[0] => Color::hex(0x8576EA),
            (color, true) => Color::hex(color).lerp(Color::WHITE, 0.16),
        }
    }

    /// Behind what is chosen.
    pub fn tint(&self, dark: bool) -> Color {
        match (self.accent, dark) {
            (color, false) => Color::hex(color).lerp(Color::WHITE, 0.85),
            (color, true) => Color::hex(0x42434E).lerp(Color::hex(color), 0.5),
        }
    }

    /// Gives the pointer its color and the windows their look and their places.
    pub fn tell_windows(&self, dark: bool) {
        let theme = self.pointers();
        if theme.starts_with(POINTER_THEME)
            && let Err(error) = paint_pointers(self.pointer, &theme)
        {
            eprintln!("the pointer keeps its color: {error}");
        }
        run(&["gsettings", "set", "org.gnome.desktop.interface", "cursor-theme", &theme]);
        run(&["gsettings", "set", "org.gnome.desktop.interface", "font-name", &format!("{} 10", self.font)]);
        if let Err(error) = crate::look::write_frames(self, dark) {
            eprintln!("the frames of the windows keep their look: {error}");
        }
        Hands::read().set();
    }
}

impl Style {
    /// The theme of the pointers: that of the person if it is there, or ours in its color.
    pub fn pointers(&self) -> String {
        let own = themes::Kind::Pointers.form(&self.pointer_theme, false);
        own.unwrap_or_else(|| pointer_theme(self.pointer))
    }

    /// For the names of the windows.
    pub fn title_font(&self) -> &str {
        if self.font_title.is_empty() { &self.font } else { &self.font_title }
    }
}

/// A date in one line, and not without anything to see.
pub fn is_form(form: &str) -> bool {
    !form.trim().is_empty() && form.chars().count() <= dates::LONGEST && !form.contains(char::is_control)
}

/// Between the names of the workspaces, so that no name can have it.
const BETWEEN_NAMES: char = '|';
/// As many letters as a small tile can show.
const LONGEST_NAME: usize = 24;

/// A name for a workspace as somebody types it, without what it cannot have.
pub fn space_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control() && *c != BETWEEN_NAMES).take(LONGEST_NAME).collect()
}

/// All names, without those at the end that say nothing.
fn space_names<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut names: Vec<String> = names.map(|name| space_name(name.trim())).collect();
    names.truncate(names.iter().rposition(|name| !name.is_empty()).map_or(0, |last| last + 1));
    names
}

/// A note fits on the lock screen, in one line of a file and in a few of the screen.
pub fn is_note(text: &str) -> bool {
    text.chars().count() <= LONGEST_NOTE && !text.contains(char::is_control)
}

const LONGEST_NOTE: usize = 200;

/// The name goes into files of others.
pub fn is_font(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || " -_.+".contains(c))
}

/// Signs in the places of letters: nobody could read the settings in them.
const SIGNS: [&str; 2] = ["D050000L", "Standard Symbols PS"];

/// Whether a family is only for one script, beside another one that has its name and the usual letters.
pub fn is_part(name: &str) -> bool {
    ["Noto Sans ", "Noto Serif "].iter().any(|family| name.starts_with(family)) && !name.contains("Mono")
}

/// Whether people can choose a family.
pub fn is_offered(name: &str) -> bool {
    is_font(name) && !name.starts_with('.') && !is_part(name) && !SIGNS.contains(&name)
}

// ---- The pointer

pub fn pointer_theme(color: u32) -> String {
    if color == POINTERS[0] { POINTER_THEME.to_string() } else { format!("{POINTER_THEME}-{color:06x}") }
}

/// Paints the pointers of the system in another color. The name of the theme has the color, because
/// programs do not read a theme again that they know.
fn paint_pointers(color: u32, theme: &str) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME") else { return Ok(()) };
    let own = Path::new(&home).join(".local/share/icons");
    if theme != POINTER_THEME && !is_painted(&own.join(theme)) {
        let from = Path::new("/usr/share/icons").join(POINTER_THEME);
        let new = own.join(format!(".{theme}"));
        _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(new.join("cursors"))?;
        std::fs::write(
            new.join("index.theme"),
            format!("[Icon Theme]\nName={theme}\nInherits={POINTER_THEME}\n"),
        )?;
        for file in std::fs::read_dir(from.join("cursors"))? {
            let file = file?;
            let place = new.join("cursors").join(file.file_name());
            if file.file_type()?.is_symlink() {
                std::os::unix::fs::symlink(std::fs::read_link(file.path())?, place)?;
            } else {
                std::fs::write(place, paint(std::fs::read(file.path())?, color))?;
            }
        }
        _ = std::fs::remove_dir_all(own.join(theme));
        std::fs::rename(new, own.join(theme))?;
    }
    forget_others(&own, POINTER_THEME, theme)
}

/// Whether all pointers are there. A computer that lost its power after it painted can leave empty ones.
fn is_painted(theme: &Path) -> bool {
    let is_full = |file: &Path| file.symlink_metadata().is_ok_and(|file| file.len() > 0);
    is_full(&theme.join("index.theme"))
        && std::fs::read_dir(theme.join("cursors"))
            .is_ok_and(|files| files.flatten().all(|file| is_full(&file.path())))
}

/// Takes away the themes that we made for the colors before this one. Their names are ours: that of
/// the theme of the system and six digits.
pub fn forget_others(folder: &Path, base: &str, now: &str) -> std::io::Result<()> {
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name != now && is_made_from(&name, base) {
            std::fs::remove_dir_all(file.path())?;
        }
    }
    Ok(())
}

fn is_made_from(name: &str, base: &str) -> bool {
    let code = name.strip_prefix(base).and_then(|rest| rest.strip_prefix('-'));
    let code = code.map(|code| code.strip_suffix("-Dark").unwrap_or(code));
    code.is_some_and(|code| code.len() == 6 && read_color(code).is_some())
}

/// The format of libXcursor: a table that says where each picture starts, and 36 bytes before its
/// pixels.
fn paint(mut file: Vec<u8>, color: u32) -> Vec<u8> {
    let word = |file: &[u8], at: usize| {
        file.get(at..at + 4).map_or(0, |bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let [hue, strength, light] = Color::hex(color).to_hsv();
    for index in 0..word(&file, 12) as usize {
        let at = word(&file, 16 + 12 * index + 8) as usize;
        let size = word(&file, at + 16) as usize * word(&file, at + 20) as usize;
        for pixel in file.get_mut(at + 36..at + 36 + size * 4).unwrap_or_default().as_chunks_mut::<4>().0 {
            let alpha = f32::from(pixel[3]) / 255.0;
            if alpha == 0.0 {
                continue;
            }
            let part = |value: u8| (f32::from(value) / 255.0 / alpha).min(1.0);
            let [old_hue, old_strength, old_light] =
                Color { r: part(pixel[2]), g: part(pixel[1]), b: part(pixel[0]), a: 1.0 }.to_hsv();
            // The fire: from red-orange to yellow. The lines and the other colors stay.
            if !(0.015..0.16).contains(&old_hue) || old_strength < 0.04 {
                continue;
            }
            let new = Color::from_hsv(hue, strength * old_strength.min(1.0), light * old_light);
            for (byte, value) in pixel.iter_mut().zip([new.b, new.g, new.r]) {
                *byte = (value * alpha * 255.0).round() as u8;
            }
        }
    }
    file
}

// ---- The wallpaper

/// A drawing that shows only this picture, as large as it has to be. The program that draws
/// ours reads the usual kinds of pictures too, but no other files.
pub fn frame(
    picture: &Path,
    (width, height): (u32, u32),
    style: &Style,
    part: Part,
) -> Result<String, Box<dyn std::error::Error>> {
    framed(&read_picture(picture)?, (width, height), style, part)
}

/// The same for what is in a file.
pub fn framed(
    bytes: &[u8],
    (width, height): (u32, u32),
    style: &Style,
    part: Part,
) -> Result<String, Box<dyn std::error::Error>> {
    let (kind, wide, high) = kind_of(bytes)?;
    let ground = style.ground.unwrap_or(0x2B2C35);
    let all = [0.0, 0.0, f64::from(width), f64::from(height)];
    let own = [f64::from(wide), f64::from(high)];
    let middle = [(all[2] - own[0]) / 2.0, (all[3] - own[1]) / 2.0].map(f64::round);
    let ([x, y, w, h], keeps) = match FITS[style.fit].0 {
        "yes" => (all, "xMidYMid meet"),
        "stretched" => (all, "none"),
        "middle" => ([middle[0], middle[1], own[0], own[1]], "none"),
        "tiled" => ([0.0, 0.0, own[0], own[1]], "none"),
        "across" => (part.whole((width, height)), "xMidYMid slice"),
        _ => (all, "xMidYMid slice"),
    };
    let image = format!(
        "<image x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"{keeps}\" \
         href=\"data:image/{kind};base64,{}\"/>",
        base64(bytes)
    );
    let drawing = if FITS[style.fit].0 == "tiled" {
        format!(
            "<defs><pattern id=\"a\" width=\"{w}\" height=\"{h}\" patternUnits=\"userSpaceOnUse\">{image}\
             </pattern></defs><rect width=\"100%\" height=\"100%\" fill=\"url(#a)\"/>"
        )
    } else {
        image
    };
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{width}\" \
         height=\"{height}\"><rect width=\"100%\" height=\"100%\" fill=\"#{ground:06x}\"/>{drawing}</svg>"
    ))
}

/// A picture as an address that can stand in a drawing.
pub fn data_of(picture: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let bytes = read_picture(picture)?;
    let (kind, ..) = kind_of(&bytes)?;
    Ok(format!("data:image/{kind};base64,{}", base64(&bytes)))
}

fn read_picture(picture: &Path) -> std::io::Result<Vec<u8>> {
    crate::files::read_small(picture, 100 << 20)
}

/// The kind of a picture, and its width and height.
fn kind_of(bytes: &[u8]) -> Result<(&'static str, u32, u32), Box<dyn std::error::Error>> {
    /// More than any screen has: the program that draws it would need a gigabyte.
    const MOST_POINTS: u64 = 250_000_000;
    let kind = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, ..] => "jpeg",
        [b'G', b'I', b'F', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => return Err("this is not a PNG, JPEG, GIF or WebP picture".into()),
    };
    let (wide, high) = size_of(bytes).ok_or("the picture is broken")?;
    if u64::from(wide) * u64::from(high) > MOST_POINTS {
        return Err("the picture has too many points".into());
    }
    Ok((kind, wide, high))
}

/// Where a screen stands among all of them: its corner and its size, as parts of the whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub corner: [f64; 2],
    pub size: [f64; 2],
}

impl Default for Part {
    fn default() -> Self {
        Self { corner: [0.0; 2], size: [1.0; 2] }
    }
}

impl Part {
    /// All screens as one place, in the points of this one and from its corner.
    fn whole(self, (width, height): (u32, u32)) -> [f64; 4] {
        let [wide, high] = [f64::from(width) / self.size[0], f64::from(height) / self.size[1]];
        [0.0 - self.corner[0] * wide, 0.0 - self.corner[1] * high, wide, high]
    }
}

/// How large a picture says that it is.
fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
    let small = |at: usize| Some(u32::from(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?)));
    let big = |at: usize| Some(u32::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?)));
    let large = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let size = match bytes {
        [0x89, ..] => (large(16)?, large(20)?),
        [b'G', ..] => (small(6)?, small(8)?),
        [b'R', ..] => match bytes.get(12..16)? {
            b"VP8X" => {
                let side = |at: usize| Some((small(at)? | u32::from(*bytes.get(at + 2)?) << 16) + 1);
                (side(24)?, side(27)?)
            }
            b"VP8L" => {
                let bits = small(21)? | small(23)? << 16;
                ((bits & 0x3FFF) + 1, (bits >> 14 & 0x3FFF) + 1)
            }
            _ => (small(26)? & 0x3FFF, small(28)? & 0x3FFF),
        },
        _ => {
            // Parts, each with its kind and its length, up to the one that says it.
            let mut at = 2;
            loop {
                let kind = *bytes.get(at + 1)?;
                match kind {
                    _ if bytes[at] != 0xFF => return None,
                    0xFF => at += 1,
                    0x01 | 0xD0..=0xD8 => at += 2,
                    0xC0..=0xCF if ![0xC4, 0xC8, 0xCC].contains(&kind) => break (big(at + 7)?, big(at + 5)?),
                    _ => at += 2 + big(at + 2)? as usize,
                }
            }
        }
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// The picture that comes after this one in its folder, and the first one after the last. With a number
/// that nobody knows before, it is any other one.
pub fn after(picture: &Path, chance: Option<u64>) -> Option<PathBuf> {
    let is_picture = |path: &PathBuf| {
        let end = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        // Some names cannot be kept in a file with lines.
        let can_be_kept = path.to_str().is_some_and(|path| !path.contains(char::is_control));
        can_be_kept && ["png", "jpg", "jpeg", "webp", "gif"].contains(&end.as_str())
    };
    let files = std::fs::read_dir(picture.parent()?).ok()?;
    let mut all: Vec<PathBuf> = files.flatten().map(|file| file.path()).filter(is_picture).collect();
    if let Some(chance) = chance {
        all.retain(|path| path != picture);
        let count = all.len().max(1) as u64;
        return all.into_iter().nth((chance % count) as usize);
    }
    all.sort_unstable();
    let next = all.iter().find(|path| path.as_path() > picture).or(all.first())?;
    (next != picture).then(|| next.clone())
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let all = part.iter().chain(&[0; 2]).take(3).fold(0_u32, |all, byte| (all << 8) | u32::from(*byte));
        for place in 0..4 {
            let letter = LETTERS[(all >> (18 - 6 * place)) as usize & 63];
            text.push(if place <= part.len() { letter as char } else { '=' });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_style_comes_back() {
        let style = Style {
            accent: 0x12AB34,
            pointer: 0x000001,
            corners: 0,
            solid: 55,
            frosted: false,
            accent_of_picture: true,
            font: "Loma".to_string(),
            clock: false,
            outline: false,
            icons: 0,
            old_icons: true,
            icon_order: 3,
            icons_sorted: true,
            icon_screen: "HDMI-A-1".to_string(),
            icon_home: false,
            icon_trash: false,
            icon_drives: false,
            icon_computer: true,
            icon_network: true,
            font_title: "Loma".to_string(),
            font_document: "Loma".to_string(),
            font_code: "Loma".to_string(),
            smoothing: 2,
            hinting: 0,
            subpixels: 3,
            icon_theme: "Papirus-Dark".to_string(),
            program_theme: "Adwaita".to_string(),
            pointer_theme: "Bibata (blue)".to_string(),
            movement: 2,
            movement_speed: 50,
            gradient: 5,
            ground_end: 0x000002,
            shuffle: true,
            picture_evening: Some(PathBuf::from("/night.png")),
            pictures: Pictures::read("DP-1:/a = b.png//HDMI-A-1:"),
            old_messages: true,
            message_counts: false,
            quiet_timed: true,
            quiet_from: 0,
            quiet_to: 1425,
            quiet_shared: false,
            quiet_full: false,
            louder: true,
            leave_time: 0,
            half_days: true,
            date: "dd/MM/yyyy = 'x'".to_string(),
            bar_form: dates::SHORT.to_string(),
            seconds: true,
            weeks: true,
            week_start: Some(5),
            since_christ: true,
            picture: Some(PathBuf::from("/home/a/My = picture.png")),
            ground: Some(0x00FF10),
            dim: 80,
            fit: 5,
            change: 60,
            warmth: 2500,
            warm_evening: true,
            dark_evening: true,
            bar_above: 3,
            bar_middle: true,
            bar_hides: 2,
            bar_names: false,
            bar_date: false,
            bar_percent: false,
            tray: false,
            tray_signs: vec![("nm-applet".to_string(), false), ("แชท".to_string(), true)],
            buttons_left: true,
            shadows: false,
            snap: false,
            follow: true,
            place: 3,
            tiling: 4,
            gap: 0,
            others: 70,
            frame: 3,
            spaces: 9,
            screens: false,
            hot_corner: true,
            games: true,
            reopen: true,
            swipe: false,
            variable_rate: true,
            menu_width: 480,
            menu_height: 900,
            menu_columns: 4,
            menu_icons: 2,
            menu_often: true,
            menu_favorites: false,
            menu_groups: false,
            menu_places: false,
            menu_recent: false,
            title_buttons: "close:icon".to_string(),
            title_double: 2,
            title_middle: 3,
            title_right: 4,
            title_wheel: 4,
            move_key: 1,
            grip: 20,
            keep_focus: true,
            switcher: 1,
            switch_all: true,
            switch_here: true,
            switch_delay: 300,
            bar_here: true,
            space_names: ["Work", "", "\u{e07}\u{e32}\u{e19}"].map(str::to_string).to_vec(),
            round: false,
            turn: true,
            corner_actions: reactions::read("lock,start:foot"),
            corner_delay: 200,
            gestures: reactions::read("overview,,,,desktop"),
            touch_edges: reactions::read("menu"),
            turns: false,
            dims: true,
            remind: false,
            remind_before: 45,
            bar_size: 72,
            bar_parts: Parts::read("clock/start/tray"),
            bar_screens: 1,
            more_bars: bars::read_bars("top size=44 hides=covered; left parts=start//"),
            own_bars: bars::read_own_bars("DP-1: none | HDMI-A-1: right"),
            hdr: true,
            lock_saver: 2,
            lock_folder: Some(PathBuf::from("/home/a/My = pictures")),
            lock_grace: 600,
            lock_clock: 2,
            lock_size: 0,
            lock_seconds: true,
            lock_date: false,
            lock_note: "Back at 3 = \"ก\"".to_string(),
            lock_blurred: false,
            lock_music: false,
            lock_missed: false,
            lock_ways: false,
            old_lock: true,
        };
        assert_eq!(Style::from_text(&style.text()), style);
        assert_eq!(Style::from_text(""), Style::default());
        let odd =
            "accent=red\ncorners=900\nsolid=0\nfont=<a>\npicture=\nelse\ntiling=odd\nspaces=0\nothers=1";
        let usual = Style { corners: 24, solid: 40, spaces: 1, others: 30, ..Style::default() };
        assert_eq!(Style::from_text(odd), usual);
    }

    /// People have these files already. The first one was written by version 0.1.0.
    #[test]
    fn a_file_of_the_first_version_is_read_as_before() {
        let file = "accent=#12ab34\npointer=#000001\ncorners=3\nsolid=55\nfont=Loma\nclock=no\noutline=no\n\
             half-days=yes\ntiling=main\ngap=5\nothers=70\nframe=3\nspaces=9\nscreens=no\nswipe=no\n\
             variable-rate=yes\nfrosted=no\naccent-of-picture=yes\nhot-corner=yes\ngames=yes\nreopen=yes\n\
             ground=#00ff10\ndim=40\nwhole=yes\nchange=60\nwarmth=2500\nwarm-evening=yes\ndark-evening=yes\n\
             bar-above=yes\nbar-middle=yes\nbar-hides=yes\nbar-names=no\nbar-date=no\nbar-percent=no\n\
             buttons-left=yes\nshadows=no\nsnap=no\nfollow=yes\nplace=cursor\ndate=dd/MM/yyyy = 'x'\n\
             bar-form=dd.MM.\nseconds=yes\nweeks=yes\nweek-start=5\nsince-christ=yes\npicture=/home/a/My = b.png\n";
        let style = Style::from_text(file);
        // Every line says something else than usual, so that none can be lost without being seen.
        let usual = Style::default().text();
        assert!(file.lines().all(|line| !usual.lines().any(|known| known == line)));
        // Only what came later is new, and says what it says without a file.
        let later = "icons=medium\nold-icons=no\nicon-order=name\nicons-sorted=no\nicon-screen=\n\
             icon-home=yes\nicon-trash=yes\nicon-drives=yes\nicon-computer=no\nicon-network=no\n\
             font-title=\nfont-document=Noto Sans\nfont-code=Noto Sans Mono\n\
             smoothing=grayscale\nhinting=slight\nsubpixels=rgb\nicon-theme=\nprogram-theme=\npointer-theme=\n\
             movement=usual\nmovement-speed=100\ngradient=none\nground-end=#3a2e6e\nshuffle=no\n\
             picture-evening=\npictures=\nold-messages=no\nmessage-counts=yes\nquiet-timed=no\n\
             quiet-from=1320\nquiet-to=420\nquiet-shared=yes\nquiet-full=yes\nlouder=no\nleave-time=10\n";
        let locks = "lock-saver=none\nlock-folder=\nlock-grace=5\nlock-clock=digits\nlock-clock-size=medium\n\
             lock-seconds=no\nlock-date=yes\nlock-note=\nlock-blurred=yes\nlock-music=yes\nlock-messages=yes\n\
             lock-buttons=yes\nold-lock=no\n";
        let signs = "tray=yes\ntray-signs=\n";
        let menu = "menu-width=620\nmenu-height=500\nmenu-columns=2\nmenu-icons=medium\nmenu-often=no\n\
             menu-favorites=yes\nmenu-categories=yes\nmenu-places=yes\nmenu-recent=yes\n";
        let devices = "turns=yes\nlight-of-room=no\nreminders=yes\nremind-before=10\n";
        let file = file.replace("picture=/", &format!("{devices}picture=/"));
        let file = file.replace("buttons-left", &format!("{signs}{menu}buttons-left"));
        let last = &usual[usual.find("title-buttons=").unwrap()..];
        assert_eq!(style.text(), file.replace("half-days", &format!("{later}half-days")) + last);
        assert!(
            last.ends_with(locks)
                && usual.contains(later)
                && usual.contains(signs)
                && usual.contains(menu)
                && usual.contains(devices)
        );
        assert_eq!((style.tiling, style.place, style.week_start), (2, 3, Some(5)));
        assert_eq!((style.ground, style.picture), (Some(0x00FF10), Some("/home/a/My = b.png".into())));

        // One that is older has fewer lines, and one of a later version has more. A person can write it too.
        let few = Style::from_text("gap=0\n# mine\nof-later=yes\n\ncorners=900\nshadows=no\nspaces=0\n");
        let wanted = Style { gap: 0, corners: 24, shadows: false, spaces: 1, ..Style::default() };
        assert_eq!(few, wanted);
        let odd = "clock=perhaps\nweeks=perhaps\ngap=-1\nwarmth=9999\ndim=x\nweek-start=7\nplace=\nfont=\ndate= \nground=x\n";
        assert_eq!(Style::from_text(odd), Style { warmth: 5500, ..Style::default() });
    }

    #[test]
    fn a_name_of_a_workspace_stays_one_name() {
        let long = "x".repeat(99);
        assert_eq!(space_name(&long).len(), LONGEST_NAME);
        assert_eq!(space_name("a|b\n<c>"), "ab<c>");
        let style = Style::default().with("space-names", "Work||Mail").unwrap();
        assert_eq!(style.space_names, ["Work", "", "Mail"]);
        assert!(style.with("space-names", &long).is_none());
        assert_eq!(style.with("space-names", "").unwrap().text(), Style::default().text());
    }

    #[test]
    fn pictures_follow_each_other() {
        let folder = std::env::temp_dir().join(format!("undora-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = |name: &str| folder.join(name);
        std::fs::write(file("a.png"), "").unwrap();
        assert_eq!(after(&file("a.png"), None), None);
        assert_eq!(after(&file("a.png"), Some(7)), None);
        for name in ["b.txt", "c.JPG", "d.webp"] {
            std::fs::write(file(name), "").unwrap();
        }
        assert_eq!(after(&file("a.png"), None), Some(file("c.JPG")));
        assert_eq!(after(&file("d.webp"), None), Some(file("a.png")));
        // One that is gone is followed by the one after its name.
        assert_eq!(after(&file("cc.png"), None), Some(file("d.webp")));
        assert_eq!(after(Path::new("/no/such/folder/a.png"), None), None);
        // By chance it is each of the others, and never the same one again.
        let mut others: Vec<_> = (0..4).filter_map(|chance| after(&file("a.png"), Some(chance))).collect();
        others.sort_unstable();
        others.dedup();
        assert_eq!(others, [file("c.JPG"), file("d.webp")]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn pointers_that_the_power_left_empty_are_painted_again() {
        let theme = std::env::temp_dir().join(format!("undora-pointers-{}", std::process::id()));
        assert!(!is_painted(&theme));
        std::fs::create_dir_all(theme.join("cursors")).unwrap();
        for file in ["index.theme", "cursors/default"] {
            std::fs::write(theme.join(file), "x").unwrap();
        }
        std::os::unix::fs::symlink("default", theme.join("cursors/arrow")).unwrap();
        assert!(is_painted(&theme));
        std::fs::write(theme.join("cursors/default"), "").unwrap();
        assert!(!is_painted(&theme));
        std::fs::remove_dir_all(&theme).unwrap();
    }

    #[test]
    fn colors_are_read() {
        assert_eq!(read_color(" #2F6fe0 "), Some(0x2F6FE0));
        assert_eq!(read_color("2ae"), Some(0x22AAEE));
        for wrong in ["", "#", "12345", "red", "+12345", "ไทย", "#12345g"] {
            assert_eq!(read_color(wrong), None, "{wrong}");
        }
        assert_eq!(write_color(0x00000A), "#00000a");
    }

    /// What we offer has to be readable below white text.
    #[test]
    fn our_accents_are_dark_enough() {
        for accent in ACCENTS {
            assert!(Color::hex(accent).contrast(Color::WHITE) >= 4.5, "{accent:06x}");
        }
    }

    #[test]
    fn only_our_own_themes_are_forgotten() {
        assert!(is_made_from("Plumora-12ab34", "Plumora") && is_made_from("Plumora-12ab34-Dark", "Plumora"));
        assert!(is_made_from("Plumora-Pointer-12ab34", "Plumora-Pointer"));
        for name in
            ["Plumora", "Plumora-Dark", "Plumora-Pointer", "Plumora-Pointer-12ab34", "Plumora-abc", "Mine"]
        {
            assert!(!is_made_from(name, "Plumora"), "{name}");
        }
    }

    #[test]
    fn base64_is_right() {
        let text = ["", "f", "fo", "foo", "foob", "fooba", "foobar"].map(|text| base64(text.as_bytes()));
        assert_eq!(text, ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg==", "Zm9vYmE=", "Zm9vYmFy"]);
    }

    #[test]
    fn only_the_fire_is_painted() {
        let pixel = |[red, green, blue]: [u8; 3]| [blue, green, red, 255];
        let mut file: Vec<u8> = b"Xcur".to_vec();
        file.extend(
            [16_u32, 1, 1, 0xFFFD_0002, 2, 28, 36, 0xFFFD_0002, 2, 1, 2, 2, 0, 0, 0]
                .map(u32::to_le_bytes)
                .concat(),
        );
        file.extend(
            [[0xFF, 0x7A, 0x1D], [255; 3], [0x7A, 0x5C, 0xFF], [0xF0, 0x35, 0x3D]].map(pixel).concat(),
        );
        let new = paint(file.clone(), 0x0000FF);
        assert_eq!(new[..64], file[..64]);
        assert_eq!(new[68..], file[68..]);
        assert!(new[64] > 240 && new[65] < 40 && new[66] < 40 && new[67] == 255, "{:?}", &new[64..68]);
        // A file that is cut does no harm.
        paint(file[..60].to_vec(), 0);
        paint(file[..20].to_vec(), 0);
    }

    #[test]
    fn a_picture_says_its_size() {
        let png = [&[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13][..], b"IHDR\0\0\x1e\0\0\0\x10\xe0"]
            .concat();
        assert_eq!(size_of(&png), Some((7680, 4320)));
        assert_eq!(size_of(b"GIF89a\x02\x00\x03\x01"), Some((2, 259)));
        assert_eq!(size_of(b"RIFF....WEBPVP8X....\0\0\0\0\x01\0\0\x02\0\0"), Some((2, 3)));
        assert_eq!(size_of(b"RIFF....WEBPVP8L....\x2f\x01\x80\0\0"), Some((2, 3)));
        let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xc4\0\x02\xff\xc2\0\x0b\x08\x01\x02\0\x05\x03";
        assert_eq!(size_of(jpeg), Some((5, 258)));
        // One that is cut, or says that it has nothing.
        for length in 0..jpeg.len() - 1 {
            assert_eq!(size_of(&jpeg[..length]), None, "{length}");
        }
        assert_eq!(size_of(b"GIF89a\0\0\x03\0"), None);
    }

    #[test]
    fn a_picture_fits_in_six_ways() {
        let file = std::env::temp_dir().join(format!("plumora-fits-{}.gif", std::process::id()));
        std::fs::write(&file, b"GIF89a\x0a\x00\x14\x00").unwrap();
        let draw = |fit: usize, part: Part| {
            frame(&file, (100, 50), &Style { fit, ..Style::default() }, part).unwrap()
        };
        let place = |x: i32, y: i32, w: i32, h: i32, keeps: &str| {
            format!("<image x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"{keeps}\"")
        };
        let whole = Part::default();
        assert!(draw(0, whole).contains(&place(0, 0, 100, 50, "xMidYMid slice")));
        assert!(draw(1, whole).contains(&place(0, 0, 100, 50, "xMidYMid meet")));
        assert!(draw(2, whole).contains(&place(0, 0, 100, 50, "none")));
        assert!(draw(3, whole).contains(&place(45, 15, 10, 20, "none")));
        assert!(draw(4, whole).contains("<pattern id=\"a\" width=\"10\" height=\"20\""));
        // The right one of two screens, of which the left one is as large.
        let right = Part { corner: [0.5, 0.0], size: [0.5, 1.0] };
        assert!(draw(5, right).contains(&place(-100, 0, 200, 50, "xMidYMid slice")));
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn every_screen_can_have_a_picture() {
        let mut all = Pictures::read("DP-1:/a//HDMI-A-1:/b/c.png//odd//:/x//DP-2:relative//e/f:/y//eDP-1:");
        assert_eq!(all.text(), "DP-1:/a//HDMI-A-1:/b/c.png//eDP-1:");
        assert_eq!((all.of("DP-1"), all.of("DP-2")), (Some(Path::new("/a")), None));
        assert_eq!(all.paths().count(), 2);
        all.set("DP-1", Some(Path::new("//z///y")));
        all.set("eDP-1", None);
        assert_eq!(all.text(), "DP-1:/z/y//HDMI-A-1:/b/c.png");
        assert_eq!(Pictures::read(&all.text()), all);
    }

    #[test]
    fn only_a_file_can_be_a_picture() {
        let folder = std::env::temp_dir().join(format!("plumora-picture-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let pipe = folder.join("pipe.png");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let (tell, hear) = std::sync::mpsc::channel();
        // It would wait for ever for somebody who writes, or read without an end.
        for odd in [pipe, PathBuf::from("/dev/full"), folder.clone()] {
            let tell = tell.clone();
            std::thread::spawn(move || tell.send(read_picture(&odd).is_err()));
            assert_eq!(hear.recv_timeout(std::time::Duration::from_secs(5)), Ok(true));
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
