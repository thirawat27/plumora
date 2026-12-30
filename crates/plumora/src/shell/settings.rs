//! One place for the settings: what the desktop can change itself, and the way to the programs
//! that change the rest.

mod acts;
mod bars;
mod facts;
mod frames;
mod gear;
mod gestures;
mod index;
mod lists;
mod look_file;
mod looks;
mod others;
mod pages;
mod report;
mod rows;
mod screens;
mod senders;
mod shortcuts;
mod small;
mod sounds;
mod startup;
mod themes;

use acts::idle_place;
use bars::{Arranging, OfBar};
use facts::has_sounds;
pub(super) use facts::{keeps_recent, text_size};
use index::{BELOW, SECTIONS, page_of};
pub(super) use lists::Choice;
use looks::{BETWEEN, IN_A_ROW, PAPERS, paper_size};
pub(super) use others::OTHERS;
use others::{about_of, abouts, slider_of};
pub(super) use others::{message_corner, message_time};
pub(super) use pages::gigabytes;
use pages::{Add, BUTTONS, CHANGES_OF_PICTURE, PAPERS_FOLDER, WEEK_STARTS};
use rows::{GAP, ROW};
use screens::{TRIAL, most_scale};
use shortcuts::is_form;
use startup::Thing;

use super::energy::{ENDS, awake_now, critical_end, drawing_of};
use super::*;
use crate::bars::Parts;
use crate::drives::{self, Then as Plugged};
use crate::letters::{Family, Samples};
use crate::notices::{Rule, Sender};
use crate::resources;
use crate::setting::Then;
use crate::style::{ACCENTS, GROUNDS, POINTERS, Style, TILINGS, read_color, to_hex, write_color};
use crate::system::programs::{Doers, KINDS, OF_THE_DESKTOP, set_doer};
use crate::system::shortcuts::User;
use crate::system::startup::{Entry, start_all};
use crate::system::{self, Hands, Screen};
use crate::themes::{Kind, Theme};
use crate::words::IN_ENGLISH;
use std::time::Instant;

/// The pages, with the picture of each and the group in which it is.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Page {
    #[default]
    Look,
    Desk,
    Bar,
    BarParts,
    Windows,
    Titles,
    Spaces,
    Gestures,
    Notifications,
    Accessibility,
    Language,
    Display,
    Sound,
    Mouse,
    Touchpad,
    Pen,
    Keyboard,
    Keys,
    Connections,
    Thunderbolt,
    Phones,
    Remote,
    Power,
    Apps,
    OpensWith,
    Startup,
    Storage,
    Resources,
    Time,
    Calendar,
    Account,
    Privacy,
    Ai,
    Care,
    About,
    Extensions,
    Things,
    Lock,
}

/// What a row changes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Act {
    Night,
    AiConnect,
    CopyConnection,
    CopyReport,
    LeaveTime,
    AiLevel,
    StopAi,
    Animations,
    /// The place among those that are offered; one more is the way to all others.
    Accent,
    PointerColor,
    Picture,
    Ground,
    Fit,
    Dim,
    Change,
    Icons,
    OldIcons,
    IconOrder,
    IconsSorted,
    IconScreen,
    IconHome,
    IconTrash,
    IconDrives,
    IconComputer,
    IconNetwork,
    Warmth,
    WarmEvening,
    DarkEvening,
    AccentOfPicture,
    Frosted,
    HotCorner,
    Games,
    Reopen,
    BarPlace,
    BarApps,
    BarHides,
    BarSize,
    BarParts,
    BarScreens,
    MoreBars,
    /// The screen whose bars the page shows, and what it changes there.
    OwnBars,
    OfBar(OfBar),
    BarNames,
    BarDate,
    BarPercent,
    MenuWidth,
    MenuHeight,
    MenuColumns,
    MenuIcons,
    MenuOften,
    MenuFavorites,
    MenuGroups,
    MenuPlaces,
    MenuRecent,
    Buttons,
    Shadows,
    Snap,
    Follow,
    NewPlace,
    Font,
    Corners,
    Solid,
    DeskClock,
    Outline,
    HalfDays,
    DateForm,
    BarForm,
    /// A part of the form that is open.
    FormPart(u8),
    Seconds,
    WeekStart,
    WeekNumbers,
    YearCount,
    /// The lid, and the power button.
    Lid,
    PowerButton,
    OldTrash,
    VariableRate,
    Hdr,
    AutoLogin,
    Reset,
    Tiling,
    Gap,
    Others,
    Frame,
    Spaces,
    Swipe,
    EachScreen,
    Quiet,
    MessageTime,
    MessageCorner,
    Sounds,
    TextSize,
    PointerSize,
    Contrast,
    ScreenReader,
    UseScreen,
    Mode,
    ColorProfile,
    NewOnesGoTo,
    Scale,
    Turn,
    Order,
    Mirror,
    Brightness,
    Louder,
    Output,
    Input,
    /// The socket of the way out, or of the one in.
    Port(bool),
    /// How the card with this number works.
    Profile(u32),
    /// Where the program with this number plays.
    PlayOn(u32),
    /// A place in `EVENTS`.
    Event(u8),
    Speed,
    Natural,
    Left,
    Tap,
    Wheel,
    Faster,
    Typing,
    Middle,
    Double,
    Numbers,
    Caps,
    ChangeKeys,
    /// The key after Super+F1 that is so many places further.
    Key(usize),
    HostName,
    Rate,
    Delay,
    Layout,
    Language,
    Power,
    /// The place in one of the two `system::idle`.
    Idle(usize),
    /// Which of them the page shows, and each of them for programs.
    IdleSource,
    IdleCable,
    IdleBattery,
    Awake,
    Critical,
    KeyLight,
    /// The place in `system::programs::KINDS`.
    Opener(usize),
    /// One of what starts with the session, its switch, its wait, and what else there is to do with it.
    Startup(usize),
    StartsIt(usize),
    StartsLater(usize),
    StartNow(usize),
    ForgetStart(usize),
    StartProgram,
    StartCommand,
    /// What happens when something of a sort is plugged in.
    PluggedIn(usize),
    Smart,
    Phones,
    Remote,
    NewRemotePassword,
    AutoTime,
    Zone,
    Guest,
    Firewall,
    Recent,
    Clipboard,
    Board,
    TitleFont,
    DocumentFont,
    CodeFont,
    Smoothing,
    Hinting,
    Subpixels,
    Movement,
    MovementSpeed,
    IconTheme,
    ProgramTheme,
    PointerTheme,
    AddTheme,
    Gradient,
    GroundEnd,
    Shuffle,
    EveningPicture,
    OnScreen,
    SaveLook,
    TakeLook,
    Tray,
    /// Where each sign of a program stands.
    TraySigns,
    TitleButtons,
    DoubleOnTitle,
    MiddleOnTitle,
    RightOnTitle,
    WheelOnTitle,
    MoveKey,
    Grip,
    KeepFocus,
    Switcher,
    SwitchAll,
    SwitchHere,
    SwitchDelay,
    BarHere,
    /// The place among the workspaces.
    SpaceName(usize),
    Round,
    TurnSpace,
    /// The place in `CORNERS` of `reactions`.
    Corner(usize),
    CornerDelay,
    /// The place in `Style::gestures`.
    Gesture(usize),
    /// The place in `EDGES`.
    TouchEdge(usize),
    Sticky,
    StickyAsk,
    SlowKeys,
    SlowTime,
    BounceKeys,
    BounceTime,
    LockSign,
    KeySounds,
    MouseKeys,
    MouseKeysSpeed,
    MouseKeysRamp,
    HoverClick,
    HoverTime,
    HoldClick,
    HoldTime,
    Flash,
    FindPointer,
    Magnifier,
    MagnifierKind,
    MagnifierSize,
    MagnifierFocus,
    /// The keys of one thing, and what can be done with them.
    Shortcut(User),
    AddKeys(User),
    ForgetKeys(User),
    AllKeysBack,
    /// A new shortcut, and what it can be for.
    NewShortcut,
    NewProgram,
    NewPage,
    NewCommand,
    OldMessages,
    MessageCounts,
    QuietTimed,
    QuietFrom,
    QuietTo,
    QuietShared,
    QuietFull,
    /// What the program may do that was chosen, and a part of it: a place in `notices::PARTS`.
    Sender,
    SenderPart(usize),
    Pad,
    PadAlone,
    PadSpeed,
    PadFaster,
    PadNatural,
    PadWheel,
    PadScroll,
    PadClick,
    TapDrag,
    DragLock,
    DragFrom,
    HeldScroll,
    TouchScreen,
    PenScreen,
    PenLeft,
    PenTip,
    PenFirst,
    PenSecond,
    PenAsMouse,
    PenSpeed,
    PenFromLeft,
    PenFromTop,
    PenWidth,
    PenHeight,
    TurnsItself,
    LightOfRoom,
    Reminders,
    RemindBefore,
    /// The lock screen.
    Saver,
    SaverFolder,
    Grace,
    LockClock,
    ClockSize,
    LockSeconds,
    LockDate,
    LockNote,
    LockBlurred,
    LockMusic,
    LockMissed,
    LockWays,
    OldLock,
}

enum Row {
    /// The light and the dark desktop.
    Looks,
    /// The wallpapers that come with the system.
    Papers,
    /// Some colors, the one there is now, and the way to all others.
    Colors(Word, [u32; 7], u32, Act),
    /// The screens as they stand.
    Screens,
    /// The desktop with its dates, and forms for one of them.
    DatePreview,
    /// The whole desktop with its bars.
    BarPreview,
    Forms(Act),
    Logo,
    Switch(Word, bool, Act),
    /// A few words side by side, of which one is on.
    Pick(Word, Vec<(String, bool)>, Act),
    /// How far it is, and what that means.
    Slide(Word, f32, String, Act),
    /// What is chosen, and the way to all there is.
    List(String, String, Act),
    /// What is so, and a question that changes it.
    Ask(Word, String, Act),
    /// The networks, as in the panel.
    Networks(f32),
    /// One of `PAGES`, by its name.
    Door(Word),
    /// A page below this one.
    Below(Page),
    /// Shows the rest of the page, or hides it again.
    More,
    Fact(String, String),
    /// What some keys do.
    Keys(&'static sheet::Shortcut),
    /// How full something is.
    Level(Word, f32, String),
    /// The battery of a mouse or a headset.
    Device(crate::power::Device),
    /// A place for a pen.
    PenTest,
    /// A Thunderbolt device, by its place in the list.
    Thunder(usize),
    /// A calendar from the net, and a field for the next one.
    WebCalendar(usize),
    NewCalendar,
    /// What a server has to know, by the place of the field, and one that is there.
    CalendarServer(usize),
    OwnServer,
    /// The way to the folder with calendars.
    CalendarFolder,
    /// A question that waits for an answer.
    Keep(u64),
    /// Where the sign of a program stands: its place among them, its name, and what is chosen.
    Sign(usize, String, Option<bool>),
    /// The buttons on the title of a window.
    TitleBar,
    /// The screen with its bars, and the parts of one of them.
    Bars,
    BarParts(Parts),
    /// The name of a workspace.
    SpaceName(usize),
    /// The name of what stands below, without a ground.
    Heading(Word),
    /// A picture or a sign with a name, and what a click does.
    Way(&'static str, Word, Act),
    Button(Icon, Word, Act),
    /// Those of the page of the shortcuts: its search, one of them with its keys and whether they were changed,
    /// one combination with its place, the keys of the first day, and the place for new ones.
    FindKeys,
    Shortcut(User, String, Vec<sheet::Cap>, bool),
    OneOfKeys(User, usize, Vec<sheet::Cap>),
    KeysWere(User, Vec<sheet::Cap>),
    KeysBack,
    Recorder,
    CommandField,
    Thing(Thing),
    /// Something that is plugged in, by its place.
    Drive(usize),
    /// The way to what a program may do with its messages.
    Sender(Sender, Rule),
    /// Something about the sound.
    Sound(sounds::Part),
}

/// Rows that stand together, and what there is to say about them.
struct Card {
    rows: Vec<Row>,
    note: Option<Word>,
}

const SIDE: f32 = 208.0;

/// What the pages show, read when one of them opens.
#[derive(Default)]
pub(super) struct Settings {
    page: Page,
    /// The page of which everything is known that it shows.
    read: Option<Page>,
    /// The families of letters, and what some of them look like.
    fonts: Vec<Family>,
    samples: Samples,
    /// The themes that others have made.
    themes: Vec<(Kind, Vec<Theme>)>,
    /// The theme of icons that our own views show.
    icons_now: Option<String>,
    /// The screen whose wallpaper is chosen. Without a name it is that of all.
    paper_of: String,
    /// What is typed above the pages.
    search: String,
    /// Whether the search has the focus already, once the window is open.
    has_begun: bool,
    /// The one to which the side was rolled.
    revealed: Option<Page>,
    /// What the list shows that is open in the place of the page.
    list: Option<Act>,
    /// The list, the language and the screen for which the choices were put together.
    pub(super) listed: Option<(Act, usize, usize)>,
    screens: Vec<Screen>,
    /// The color profiles that there are, and which screen has which.
    profiles: Vec<PathBuf>,
    chosen_profiles: Vec<(String, PathBuf)>,
    /// The scale that the hand is choosing.
    scale: Option<u32>,
    /// What waits until the hand rests.
    waiting: Vec<Act>,
    /// The color that is chosen freely: its hue, strength and light, and its name.
    color: [f32; 3],
    color_name: String,
    /// The place of the screen that is changed.
    screen: usize,
    /// How the screens were before the last change, until somebody says that it is good.
    before: Option<(Vec<Screen>, Instant)>,
    mirrors: bool,
    pub(super) hands: Hands,
    /// The address of a calendar that somebody types, and whether the last one was none.
    address: String,
    has_failed: bool,
    /// The address, the name and the password of a server for calendars, while somebody writes them.
    server: [String; 3],
    has_no_server: bool,
    /// What somebody has drawn to try a pen.
    strokes: Vec<Vec<Vec2>>,
    idle: [system::Idle; 2],
    /// Whether the page shows those for the battery.
    idle_battery: bool,
    /// The place in `ENDS`.
    critical: usize,
    openers: Vec<Doers>,
    /// The places in `LANGUAGES` that are built, for a computer with the desktop alone.
    built: Vec<usize>,
    /// Those of Debian in which the desktop itself has no words: the locale, the name, and that in English.
    languages: Vec<(String, String, String)>,
    startup: Vec<Entry>,
    plugged_in: [Plugged; 5],
    pub(super) text_size: u32,
    pub(super) contrast: bool,
    pub(super) sounds: bool,
    /// The sounds for what happens, in the order of `EVENTS`.
    events: [undora_shared::events::Sound; undora_shared::events::EVENTS.len()],
    message_time: u32,
    /// A place in `CORNERS`.
    message_corner: usize,
    /// The program whose messages are looked at.
    sender: String,
    /// What the lid and the power button do, in the words of logind.
    buttons: [String; 2],
    has_lid: bool,
    old_trash: bool,
    auto_login: bool,
    /// Whether a page shows everything, not only what most people come for.
    pub(super) is_open: bool,
    /// The same for the parts of a date.
    has_parts: bool,
    /// What is searched in an open list, the order of its choices, and how many stand in front.
    filter: String,
    order: (Vec<usize>, usize),
    /// Whether the list has just opened, and what is typed shall go into its search.
    is_new: bool,
    host: String,
    recent: bool,
    clipboard: bool,
    phones: Option<bool>,
    auto_time: bool,
    zone: String,
    guest: bool,
    firewall: bool,
    /// Whether AI programs may ask, what they may do by themselves and until when, and what they did.
    ai: bool,
    ai_level: (usize, u64),
    ai_task: Option<ai::Task>,
    ai_done: Vec<(String, String)>,
    /// Whether the connection for them was just copied.
    copied: bool,
    /// Whether the report about the computer was.
    reported: bool,
    powers: Vec<Power>,
    /// What is in use and all there is, of the memory and of the disk, in bytes.
    memory: Option<(u64, u64)>,
    disk: Option<(u64, u64)>,
    largest: Vec<(String, u64)>,
    facts: Vec<(Option<Word>, String)>,
    /// The button of the title bar that is chosen: a place in `BUTTONS` of `system::frames`.
    title_button: Option<usize>,
    arranging: Arranging,
    pub(super) mine: shortcuts::Mine,
}

impl Page {
    /// What a command calls it.
    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }

    pub fn named(name: &str) -> Option<Self> {
        let mut all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter()).map(|(page, ..)| *page);
        all.find(|page| page.name() == name)
    }
}

impl Settings {
    pub(super) fn is_at(&self, page: Page) -> bool {
        self.page == page
    }
}

impl Shell {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let (color, line) = (ui.surface.text(), ui.surface.separator());
        let hint = self.say(Word::FindSetting);
        let place = self.turn(area, rect(area.min.x, area.min.y, SIDE, 36.0));
        let mut entered = false;
        ui.at(Id::new("find"), place, |ui| {
            // A field has a ground of its own only on glass; here nobody would see where it is.
            ui.surface.glass = true;
            let field = ui.add(TextField::new(hint, &mut self.settings.search).search().width(SIDE));
            if !std::mem::replace(&mut self.settings.has_begun, true) {
                ui.ctx.set_focus(Some(field.id));
            }
            told::is_search(ui, &field);
            entered = field.submitted(ui);
        });
        let side =
            Rect::from_min_max(vec2(area.min.x, area.min.y + 48.0), vec2(area.min.x + SIDE, area.max.y));
        let side = self.turn(area, side);
        ui.at(Id::new("side"), side, |ui| {
            let scroll = Scroll::vertical();
            self.reveal_page(ui, &scroll, side.height());
            roll(ui, &scroll, side.height(), |ui| self.side(ui, entered));
        });
        let middle = self.turn(area, rect(area.min.x + SIDE + 14.0, area.min.y, 1.0, area.height()));
        ui.painter().line(middle.min, vec2(middle.min.x, area.max.y), 1.0, line);

        let content = area.width() - SIDE - 30.0;
        let body = self.turn(area, rect(area.max.x - content, area.min.y, content, area.height()));
        let all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let page =
            all.clone().find(|(page, ..)| *page == self.settings.page).map_or(Word::Settings, |page| page.2);
        let mut start = body.min.x;
        let mut title = self.say(page).to_string();
        let above = BELOW.iter().find(|(page, _)| *page == self.settings.page).map(|(_, above)| *above);
        let open_one = self.name_of_open_one();
        if self.settings.list.is_some() || above.is_some() || open_one.is_some() {
            let place = self.turn(body, rect(body.min.x, body.min.y, 34.0, 34.0));
            let r = spot(ui, "back", place, false);
            named(ui, &r, self.say(Word::Back));
            ui.painter().icon(place.center(), 18.0, self.way_back(), color);
            if r.clicked && !self.leave_open_one() && self.settings.list.take().is_none() {
                self.turn_to(above.unwrap_or(Page::Look));
            }
            start += 44.0;
        }
        if let Some(act) = self.settings.list {
            title = self.name_of_list(act);
        }
        title = open_one.unwrap_or(title);
        let bold = TextStyle::new(22.0).weight(Weight::Bold).max_lines(1);
        let place = rect(start, body.min.y, body.max.x - start - 48.0, 36.0);
        self.write(ui, self.turn(body, place), &title, bold, color);
        let place = self.turn(body, rect(body.max.x - 34.0, body.min.y, 34.0, 34.0));
        let r = spot(ui, "close", place, false);
        named(ui, &r, self.say(Word::Close));
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if r.clicked {
            self.open = None;
        }
        self.wait_for_answer(ui);
        if let Some(wait) = self.settle(false) {
            ui.ctx.request_repaint_after(wait);
        }
        let rest = Rect::from_min_max(vec2(body.min.x, body.min.y + 50.0), body.max);
        self.follow_list();
        if !self.settings.samples.is_empty() && !self.settings.list.is_some_and(themes::is_font_list) {
            self.follow_samples(ui, Act::Font, &[]);
            self.settings.samples.clear();
        }
        self.follow_recorder();
        if let Some(act) = self.open_list() {
            if matches!(act, Act::Accent | Act::PointerColor | Act::Ground | Act::GroundEnd) {
                return self.choose_color(ui, rest, act);
            }
            if !matches!(act, Act::DateForm | Act::BarForm | Act::TraySigns | Act::Sender) && !is_form(act) {
                return self.show_list(ui, rest, act);
            }
        }
        if self.settings.read != Some(self.settings.page) {
            return;
        }
        ui.at(Id::new(("page", self.settings.page as usize, self.settings.list.is_some())), rest, |ui| {
            let scroll = Scroll::vertical();
            self.reveal_network(ui, &scroll, rest);
            roll(ui, &scroll, rest.height(), |ui| match self.settings.page {
                Page::Extensions => self.extensions_page(ui),
                Page::Things => self.things_page(ui),
                _ => self.show_page(ui),
            });
        });
    }

    /// The name of the extension or the thing whose page is open.
    fn name_of_open_one(&self) -> Option<String> {
        match self.settings.page {
            Page::Extensions => self.name_of_open_extra(),
            Page::Things => self.name_of_open_thing(),
            _ => None,
        }
    }

    fn leave_open_one(&mut self) -> bool {
        match self.settings.page {
            Page::Extensions => self.leave_extra(),
            Page::Things => self.leave_thing(),
            _ => false,
        }
    }

    pub fn show_languages(&mut self) {
        self.show_settings(Page::Language);
    }

    /// Opens the settings on a page, or turns to it if they are open.
    pub fn show_settings(&mut self, page: Page) {
        if self.open != Some(View::Settings) {
            self.toggle(View::Settings);
        }
        self.turn_to(page);
    }

    pub(super) fn turn_to(&mut self, page: Page) {
        // The next page reads what is kept, and would forget what still waits.
        self.settle(true);
        // A command can ask for a page that is not there, such as that of a touchpad. The one above it is
        // about the same.
        let above = || BELOW.iter().find(|(below, _)| *below == page).map(|(_, above)| *above);
        let page = if self.has_page(page) { page } else { above().unwrap_or_default() };
        (self.settings.page, self.settings.list) = (page, None);
        // Such a page begins with its list.
        (self.extras.page, self.things.page) = (None, None);
        // Somebody who searches does not have to look for the rest as well.
        self.settings.is_open = !self.settings.search.trim().is_empty();
        self.read_settings();
    }

    pub(super) fn name(&self, word: Word) -> String {
        self.say(word).to_string()
    }

    /// The name of a program by that of its file.
    pub(super) fn app_name(&self, file: &str) -> String {
        let id = file.trim_end_matches(".desktop");
        self.apps.iter().find(|app| app.id == id).map_or(id, |app| &app.name).to_string()
    }

    /// The programs that can belong to a key, a corner or a gesture. The others have a name that cannot stand in a
    /// file of ours, such as one with a space, and would be forgotten.
    pub(super) fn nameable_apps(&self) -> impl Iterator<Item = &App> {
        self.apps.iter().filter(|app| crate::reactions::is_program(&app.id))
    }

    fn name_of_list(&self, act: Act) -> String {
        if self.reaction_of(act).is_some() {
            return self.name_of_trigger(act);
        }
        if let Some(name) = self.name_of_sound_list(act) {
            return name;
        }
        self.name(match act {
            Act::Mode => Word::Resolution,
            Act::ColorProfile => Word::ColorProfile,
            Act::NewOnesGoTo => Word::NewOnesGoTo,
            Act::Output => Word::PlayOn,
            Act::Input => Word::ListenWith,
            Act::Zone => Word::TimeZone,
            Act::Startup(index) => {
                return self.settings.startup.get(index).map_or_else(String::new, |one| one.app.name.clone());
            }
            Act::PluggedIn(sort) => pages::PLUGGED_IN[sort],
            Act::StartProgram => Word::OpenApp,
            Act::StartCommand => Word::RunCommand,
            Act::Opener(kind) => KINDS[kind].word,
            Act::Shortcut(user) => return self.name_of_user(user),
            Act::NewShortcut => Word::NewKeys,
            Act::NewProgram => Word::OpenApp,
            Act::NewPage => Word::PageOrSwitch,
            Act::NewCommand => Word::RunCommand,
            Act::Sender => return self.name_of_sender(),
            _ => about_of(act).map_or(Word::Settings, |about| about.word),
        })
    }

    /// What has to be done when the window closes, in whatever way. It looks as it was until it is gone.
    pub fn rest_settings(&mut self) {
        self.settle(true);
        self.undo_screens();
    }

    /// The window is gone, and another time it begins anew.
    pub fn end_settings(&mut self) {
        self.rest_settings();
        self.settings.scale = None;
        self.settings.strokes.clear();
        self.settings.address.clear();
        // A password does not wait here for somebody else.
        self.settings.server = Default::default();
        (self.settings.list, self.settings.listed, self.settings.read) = (None, None, None);
        self.settings.search.clear();
        (self.settings.has_begun, self.settings.revealed) = (false, None);
        self.settings.paper_of.clear();
    }

    pub fn forget_screen(&mut self, screen: u32) {
        self.outputs.retain(|known| known.number != screen);
        self.places.retain(|(known, _), _| *known != screen);
        self.bars.forget(screen);
        self.forget_signs(screen);
        // The bar that would take it away is gone.
        self.forget_peek(screen);
    }

    /// Starts what the person wants after every login, but not again when only the desktop does.
    pub fn start_programs(&self) {
        let before = self.last_programs();
        let before: Vec<App> = self.apps.iter().filter(|app| before.contains(&app.id)).cloned().collect();
        let language = self.language.clone();
        // Some come later than others.
        std::thread::spawn(move || {
            start_all(language.keys(), before, || {
                if kept("phones").is_some_and(|text| text.trim() == "on") {
                    run(&["kdeconnectd"]);
                }
            });
        });
    }

    /// The programs of GTK follow, as they do with the look.
    pub(super) fn set_still(&mut self, still: bool) {
        self.still = still;
        keep("animations", if still { "off\n" } else { "on\n" });
        let value = if still { "false" } else { "true" };
        run(&["gsettings", "set", "org.gnome.desktop.interface", "enable-animations", value]);
        self.later(Act::Animations);
    }

    /// The look of the first day. What the person has is only gone after a question.
    pub fn usual_look(&mut self) {
        self.take_style(Style::default());
    }

    /// What another program has put into the files of the person. Without this, the next change
    /// here would write the old choices over them.
    pub fn read_again(&mut self) {
        self.pins = choices::pins();
        let still = is_still();
        if still != self.still {
            self.set_still(still);
        }
        self.dark = look::is_dark();
        self.take_style(Style::read());
        self.follow_hands(&Hands::read());
        self.set_dark(self.dark);
        // The next change there writes down all of them, and would bring back the old ones.
        if self.open == Some(View::Settings) {
            self.read_settings();
        }
    }

    /// Everything that it says, at once.
    pub(super) fn take_style(&mut self, style: Style) {
        let before = std::mem::replace(&mut self.style, style);
        if self.warm && before.warmth != self.style.warmth {
            self.set_warm(true);
        }
        self.follow_calendar();
        self.show_paper();
        if (before.icons, before.old_icons) != (self.style.icons, self.style.old_icons) {
            self.tell_old_icons();
        }
        self.tell_themes();
        letters::tell(&self.style);
        self.style.tell_windows(self.dark);
        if (before.turns, before.dims) != (self.style.turns, self.style.dims) {
            self.follow_senses();
        }
        // A list that is open marks what is chosen now.
        self.settings.listed = None;
    }

    /// The next way in which the windows arrange themselves.
    pub fn next_tiling(&mut self) {
        self.arrange(TILINGS[(self.style.tiling + 1) % TILINGS.len()].0);
    }

    pub fn arrange(&mut self, way: &str) {
        self.style.tiling = TILINGS.iter().position(|(known, _)| *known == way).unwrap_or(0);
        self.style.keep();
        self.style.tell_windows(self.dark);
    }
}

const INTERFACE: &str = "org.gnome.desktop.interface";
const ACCESS: &str = "org.gnome.desktop.a11y.interface";
const PRIVACY: &str = "org.gnome.desktop.privacy";
const SOUND: &str = "org.gnome.desktop.sound";

/// Whether the person has turned off everything that moves.
pub fn is_still() -> bool {
    kept("animations").is_some_and(|text| text.trim() == "off")
}

/// Whether what the desktop shows has to stand out more.
pub(super) fn is_strong() -> bool {
    system::setting(ACCESS, "high-contrast") == "true"
}

pub(super) fn is_smart() -> bool {
    kept("smart").is_none_or(|text| text.trim() != "off")
}
