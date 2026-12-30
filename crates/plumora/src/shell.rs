//! What the desktop shows and does. `wayland.rs` puts each view on the screen.

use crate::apps::{self, App, Group};
use crate::bars::Edge;
use crate::dates;
use crate::find::Files;
use crate::login::Login;
use crate::style::{self, Style};
use crate::words::{LANGUAGES, Language, Word};
use crate::worker::Worker;
use crate::{letters, look};
use alovira::access::Role;
use alovira::icons;
use alovira::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod access;
mod afar;
mod again;
mod ai;
mod badges;
mod bar;
mod bars;
mod board;
mod calendar;
mod card;
mod carry;
pub mod changes;
mod choices;
mod clips;
mod clock;
mod column;
mod compare;
mod computer;
mod deeds;
mod desk;
mod devices;
mod drives;
mod emoji;
mod energy;
mod extras;
mod frost;
mod inbox;
mod kept;
pub mod leave;
mod letter;
pub mod level;
mod locked;
pub mod media;
mod messages;
mod more;
mod motion;
mod nest;
mod networks;
mod overview;
mod page;
mod paper;
mod parts;
mod peek;
mod plans;
mod players;
mod popups;
mod privacy;
mod quick;
mod rail;
mod roll;
mod run;
pub mod settings;
mod sheet;
mod sky;
mod sounds;
mod spaces;
mod stage;
mod start;
mod things;
mod timer;
pub mod told;
mod tray;

pub use bar::show_battery;
use bar::{bar_time_style, name_of};
pub use bars::{Bars, Sides};
pub use board::{Board, Layout, POINTER, Typed};
pub use clock::{Face, Now, edged};
use computer::*;
pub use desk::{Clip, Errand, IconsFace, Over, forget_pictures};
use extras::Popup;
pub use kept::{keep, keep_in, keep_secret, kept};
pub use locked::{Deed, Locked, SaverLook, is_bright_above, looks};
pub use media::{clean, hear_changes};
use messages::*;
use motion::{faded, lively, panel, presence, room};
pub use overview::Space;
pub use paper::Output;
use paper::copy_text;
pub use paper::{
    Painted, Paper, careful_drawer, convert, feed, is_bright, is_bright_behind, is_bright_below_icons,
};
use parts::*;
pub use parts::{decode_png, draw_text, label, picture, read_png, spot, width_of, write};
pub use peek::Peek;
pub use roll::roll;
use roll::{FADE, roll_to, show_rest};
pub use run::COMPLETE;
pub use settings::{Act, Page, is_still};
pub use stage::send_messages_to;
use start::{PINNED, Shelf};
pub use things::{GHOST, ThingFace, forget_thing};
use told::{announce, group, is_a, named, passage};
pub use tray::{read_wishes, write_wishes};

/// Space around everything that floats, in which its shadow falls.
pub const MARGIN: f32 = 10.0;
const BAR_HEIGHT: f32 = 56.0;
/// What the windows leave free for the bar: it and the space below it.
pub const BAR_ZONE: f32 = BAR_HEIGHT + MARGIN;
const BUTTON: f32 = 44.0;
const ROW: f32 = 48.0;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum View {
    Wallpaper,
    /// The files on the desktop.
    Icons,
    /// The time, large, on the desktop.
    Clock,
    Bar,
    Start,
    Quick,
    /// What a program on the bar offers.
    Choices,
    /// The picture of a window, while the pointer rests on it on the bar.
    Peek,
    /// All windows, and the workspaces.
    Overview,
    Settings,
    /// How loud or how bright it is, for a moment.
    Level,
    /// A picture that a tool shows, such as a QR code.
    Card,
    /// Whether the session shall really end.
    Leave,
    /// What another program shows or asks.
    Page,
    /// Emoji to type.
    Emoji,
    /// All shortcuts.
    Sheet,
    /// A line for a command.
    Run,
    /// What was copied before.
    Clips,
    /// The keyboard on the screen. It stays while others open.
    Board,
    /// What a pointer that rests does next.
    Clicks,
    Login,
    /// The messages that have just come. It opens beside all others.
    Popups,
    /// The signs of programs behind the arrow, or the menu of one.
    Tray,
    /// What a sign says, while the pointer rests on it.
    Tip,
    /// What an extension shows when it is clicked, or the menu of a thing on the desktop.
    Extra,
    /// Something on the desktop with this number.
    Thing(u32),
}

/// A window of a program.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub number: u32,
    pub title: String,
    pub app: String,
    pub active: bool,
    /// Whether it is put away on the bar.
    pub hidden: bool,
    /// Whether it asks for attention, and whether it is on a workspace that is not seen.
    pub wants: bool,
    pub away: bool,
    /// The numbers of the screens on which it is.
    pub screens: Vec<u32>,
    /// Whether it fills the screen, or all of it that the bars leave.
    pub full: bool,
    pub large: bool,
}

/// How a window looks, made small: 8 bit RGBA.
pub struct Picture {
    pub size: (u32, u32),
    pub pixels: Rc<Vec<u8>>,
    /// Changes with every new picture of the window.
    pub turn: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Size {
    Own,
    Maximized,
    Full,
}

/// What the desktop wants from the compositor.
#[derive(Clone, Copy, Debug)]
pub enum Wish {
    Activate(u32),
    Minimize(u32),
    Close(u32),
    Size(u32, Size),
    /// Goes to a workspace: the number of its screen, or 0 for all, and its own.
    Go(u32, u32),
    /// Takes the workspace with this number away on every screen, since all have the same names. Its windows
    /// come to the one before it.
    RemoveSpace(u32),
}

/// See `Shell::state`.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    open: Option<View>,
    language: String,
    style: Style,
    network: networks::Link,
    switches: [bool; 7],
    pins: Vec<String>,
    order: Vec<u32>,
}

#[derive(Default)]
pub struct Shell {
    pub apps: Vec<App>,
    pub windows: Vec<Window>,
    /// The icons of windows whose program has no file. To look for one takes long.
    strangers: RefCell<HashMap<String, Option<PathBuf>>>,
    pub wishes: Vec<Wish>,
    pub open: Option<View>,
    /// Whether the bar has the keyboard.
    pub is_in_bar: bool,
    pub reader: crate::reader::Reader,
    /// Whether the lock is before the screen, so that nothing may be read out.
    pub is_locked: bool,
    pub dark: bool,
    /// Whether the rest of Undora OS is there, and not only its desktop on another Debian.
    whole: bool,
    pub language: Language,
    /// The size of the screen, in points.
    pub screen: (u32, u32),
    pub spaces: Vec<Space>,
    /// The workspace that gets a name in the overview, what is typed for it, and whether that has just begun.
    naming: Option<(u32, String, bool)>,
    /// The screen that others look at, which the desktop leaves to the windows.
    pub stage: Option<u32>,
    /// Whether its picture stands still.
    pub frozen: bool,
    /// The programs that are always on the bar.
    pins: Vec<String>,
    choices: Option<choices::Choices>,
    /// Their lines as they were shown last, for while they go.
    choice_lines: Vec<choices::Line>,
    pub desk: desk::Desk,
    pub devices: devices::Devices,
    plans: plans::Plans,
    /// Whether the compositor gives pictures of the windows, and those that there are.
    pub has_pictures: bool,
    pub pictures: HashMap<u32, Picture>,
    pub peek: Option<Peek>,
    /// Whether the person wants nothing to move.
    pub still: bool,
    /// The programs whose last window was closed, the newest first.
    ashes: Vec<App>,
    /// Programs that belong together, by their identifiers.
    nests: Vec<Vec<String>>,
    /// The programs that the next session opens again.
    again: again::Again,
    timer: Option<timer::Timer>,
    /// When a timer has ended, for a moment of joy.
    cheer: Option<std::time::Instant>,
    /// The minute of the day that the sky of the wallpaper shows, or that of noon.
    sky: Option<u32>,
    pub bars: Bars,
    /// Where the programs are on each bar, for the wheel of the mouse.
    places: HashMap<(u32, Edge), Vec<(Rect, App)>>,
    /// The screen whose bar is drawn or used now.
    pub here: u32,
    /// How far the wheel has turned since the last step.
    turned_by: f32,
    /// The programs that start, and since when.
    starting: Vec<(String, std::time::Instant)>,
    /// Whether the choices belong to another place now.
    pub moved: bool,
    pub level: Option<level::Level>,
    pub access: access::Access,
    /// What is typed in the start menu.
    search: String,
    files: Files,
    shelf: Shelf,
    menu: start::Menu,
    runner: run::Runner,
    clips: clips::Clips,
    /// Whether the start menu asks how to end.
    ending: bool,
    pub leaving: leave::Leaving,
    /// Whether the panel lists the messages in place of the calendar.
    reading: bool,
    /// Text from the clipboard, and the view that has asked for it.
    pub pasted: Option<(View, String)>,
    pub drives: drives::Drives,
    messages: Vec<Message>,
    pub notices: crate::notices::Notices,
    pub popups: popups::Popups,
    answer: Option<popups::Answer>,
    /// The programs of which the list shows all messages.
    unfolded: Vec<String>,
    /// Whether all radios are off. `None` is a computer without one.
    flying: Option<bool>,
    /// Whether messages wait there without showing up.
    quiet: bool,
    /// The month in the panel, counted from this one.
    turned: i64,
    volume: f32,
    muted: bool,
    pub sound: sounds::Sound,
    afar: afar::Afar,
    pub media: media::Media,
    players: players::Players,
    /// What connects the computer, if anything does.
    network: networks::Link,
    networks: networks::Networks,
    battery: Option<(u32, bool)>,
    /// When these two were read.
    looked: Option<std::time::Instant>,
    /// How bright the screen is, if the computer can change that.
    brightness: Option<f32>,
    /// Whether it is on, if there is one.
    bluetooth: Option<bool>,
    power: Option<Power>,
    energy: energy::Energy,
    /// Whether the screens are darker, because nobody seems to be there.
    pub dimmed: bool,
    /// Whether a low battery has changed that, and what it was before.
    saved_power: Option<Power>,
    /// Whether that was done for the battery as it is now.
    saves: bool,
    settings: settings::Settings,
    /// What an open list of the settings offers.
    choices_now: Vec<settings::Choice>,
    /// When something of the settings is handed over.
    settings_due: Option<std::time::Instant>,
    pub style: Style,
    /// Whether it was evening when that was last looked at.
    evening: Option<bool>,
    /// When the picture of the wallpaper came, for the next one. This clock goes on while the computer
    /// sleeps.
    changed: Option<SystemTime>,
    /// How often the picture of the wallpaper has changed.
    turn_of_paper: u32,
    /// The wallpapers of the screens, made soft, and how many of them there were.
    frosts: HashMap<u32, Rc<frost::Frost>>,
    turn_of_frost: u64,
    /// The keyboard on the screen, while it is there.
    pub board: Option<Board>,
    /// Whether the compositor gives keys that do something else to whoever records a shortcut.
    pub can_have_all_keys: bool,
    /// Whether the compositor lets it type, and whether there is a touchscreen, which needs it most.
    pub can_type: bool,
    pub has_touch: bool,
    /// The screens, with their names and where they stand.
    outputs: Vec<Output>,
    /// The wallpapers that were drawn and are not on their screens yet.
    pub papers: Vec<Painted>,
    /// Whether the wallpaper is bright where the large clock stands.
    pub bright: bool,
    /// Whether everything has to stand out more.
    pub contrast: bool,
    /// How large the person wants letters, in percent, and how much larger the views are because of it. Nothing
    /// is zero until it is known.
    pub letters: u32,
    pub zoom: f32,
    /// Whether the programs share the computer by themselves.
    smart: bool,
    sharing: crate::resources::Sharing,
    warm: bool,
    recording: bool,
    /// What other programs show, the first one now and the others after it.
    pages: page::Pages,
    /// Whether the first one has another size now, or is another one.
    pub page_moved: bool,
    /// The picture of the card, and its lines.
    card: Option<(PathBuf, String)>,
    /// There before a session, and then it is all there is.
    pub login: Option<Login>,
    /// There while the screen is locked, in a process of its own.
    pub locked: Option<Locked>,
    /// Asks other programs, for which nobody who draws can wait.
    pub worker: Worker,
    /// The signs of programs that run in the background.
    pub tray: tray::Tray,
    pub extras: extras::Extras,
    pub things: things::Things,
}

impl Shell {
    pub fn new() -> Self {
        let language = Language::of_session();
        let mut shell = Self {
            apps: apps::installed(&language),
            pins: choices::pins(),
            smart: settings::is_smart(),
            timer: timer::kept_timer(),
            nests: nest::kept_nests(),
            menu: start::Menu::kept(),
            network: network().into(),
            battery: battery(),
            things: things::kept_things(),
            ..Self::before_login()
        };
        shell.follow_hands(&crate::system::Hands::read());
        let (dark, style) = (shell.dark, shell.style.clone());
        shell.worker.tell("look", move || look::keep_together(dark, &style));
        shell.tell_window_menu();
        shell.take_old_size();
        shell.follow_service();
        shell.follow_sounds();
        shell.follow_plugs();
        shell
    }

    /// The menu of the windows has the words of this language.
    fn tell_window_menu(&self) {
        let language = self.language.clone();
        self.worker.tell("window menu", move || crate::system::window_menu::write(&language));
    }

    /// Without the programs and what else only a session needs.
    pub fn before_login() -> Self {
        let mut shell = Self {
            language: Language::of_session(),
            dark: look::is_dark(),
            whole: crate::system::is_whole(),
            still: settings::is_still(),
            contrast: settings::is_strong(),
            letters: settings::text_size(),
            style: Style::read(),
            ..Default::default()
        };
        shell.follow_calendar();
        shell
    }

    /// What more than one view shows. After a change all of them are drawn again.
    pub fn state(&self) -> State {
        State {
            open: self.open,
            language: self.language.locale().to_string(),
            style: self.style.clone(),
            network: self.network.clone(),
            switches: [
                self.dark,
                self.still,
                self.contrast,
                self.muted || self.volume == 0.0,
                self.timer.is_some(),
                self.board.is_some(),
                self.is_awake(),
            ],
            pins: self.pins.clone(),
            order: self.bars.order.clone(),
        }
    }

    /// The size of a view on a screen, with its margin. 0 is as large as the screen.
    pub fn size(&self, view: View) -> (u32, u32) {
        // The keyboard on the screen covers nothing that opens.
        let below = if view == View::Board { 0.0 } else { self.board_height() };
        self.size_in(view, self.room().y - below)
    }

    /// The same where there is so much room from above to below.
    fn size_in(&self, view: View, high: f32) -> (u32, u32) {
        let (width, height) = match view {
            View::Wallpaper | View::Login | View::Overview => return (0, 0),
            // It is there before the size of the screen is known, and fits on every one.
            View::Clock => return self.thing_size(crate::things::CLOCK),
            View::Thing(id) => return self.thing_size(id),
            View::Popups => return self.popups_size(),
            View::Bar => {
                let bar = self.bar_now();
                let depth = bar.depth() as u32;
                return if bar.edge.is_upright() { (depth, 0) } else { (0, depth) };
            }
            // As high as the room that the bar leaves.
            View::Icons => return (self.icons_width(), 0),
            View::Start => (self.style.menu_width as f32, self.style.menu_height as f32),
            View::Quick => (
                372.0,
                self.usual_height()
                    + self.media_height()
                    + self.prints_height()
                    + self.height_of_watchers()
                    + self.extra_tiles_height(),
            ),
            View::Card => (420.0, 520.0),
            View::Page => self.page_size(),
            View::Leave => self.leave_size(),
            View::Choices => self.choices_size(),
            View::Peek => (Self::PEEK.0 + 20.0, Self::PEEK.1 + 20.0),
            View::Settings => (920.0, 620.0),
            View::Level => (300.0, 52.0),
            View::Emoji => (430.0, 440.0),
            View::Sheet => (900.0, 666.0),
            View::Run => run::SIZE,
            View::Clips => clips::SIZE,
            View::Board => self.board_size(),
            View::Tray => self.tray_size(),
            View::Tip => self.tip_size(),
            View::Clicks => Self::clicks_size(),
            View::Extra => self.popup_size(),
        };
        let fit = |wanted: f32, most: f32| (wanted + 2.0 * MARGIN).min(most.max(200.0)) as u32;
        (fit(width, self.room().x), fit(height, high))
    }

    /// Whether every screen has workspaces of its own, and there is more than one.
    fn is_apart(&self) -> bool {
        let first = self.spaces.first().map_or(0, |space| space.screen);
        first != 0 && self.spaces.iter().any(|space| space.screen != first)
    }

    /// The workspaces of this screen.
    fn spaces_here(&self) -> impl Iterator<Item = &Space> {
        self.spaces.iter().filter(|space| space.screen == 0 || space.screen == self.here)
    }

    /// The windows that belong to this screen. One that is nowhere can be reached from all.
    fn windows_here(&self) -> impl Iterator<Item = &Window> {
        let all = !self.is_apart();
        self.windows.iter().filter(move |window| {
            all || window.screens.is_empty() || window.screens.contains(&self.here)
                // The stage has no bar of its own.
                || self.stage.is_some_and(|stage| window.screens.contains(&stage))
        })
    }

    /// The program to which a window belongs.
    fn app_of(&self, window: &Window) -> App {
        let owner = self.apps.iter().find(|app| app.owns(&window.app));
        let app = owner.or_else(|| self.apps.iter().find(|app| app.runs_as(&window.app))).cloned();
        app.unwrap_or_else(|| {
            let mut icons = self.strangers.borrow_mut();
            let icon = icons.entry(window.app.clone()).or_insert_with(|| apps::icon_of_window(&window.app));
            App::unknown(&window.app, &window.title, icon.clone())
        })
    }

    /// The programs with these names that are installed.
    fn known<'a, S: AsRef<str>>(&'a self, names: &'a [S]) -> impl Iterator<Item = &'a App> {
        names.iter().filter_map(|id| self.apps.iter().find(|app| app.id == id.as_ref()))
    }

    /// Behind what is chosen.
    pub fn tint(&self) -> Color {
        self.style.tint(self.dark)
    }

    /// Divides the computer between the programs anew.
    pub fn share(&mut self) {
        let apps = &self.apps;
        let owner = |window: &Window| {
            let known = apps.iter().find(|app| app.owns(&window.app));
            known.or_else(|| apps.iter().find(|app| app.runs_as(&window.app)))
        };
        let work = self.sharing.follow(self.smart, &self.windows, owner);
        self.worker.tell("shares", work);
    }

    pub fn say(&self, word: Word) -> &'static str {
        self.language.say(word)
    }

    /// How high the panel with the calendar is without what only is there sometimes.
    fn usual_height(&self) -> f32 {
        const CALENDAR: f32 = 626.0;
        const BRIGHTNESS: f32 = 44.0;
        if self.brightness.is_some() { CALENDAR + BRIGHTNESS } else { CALENDAR }
    }

    /// The sign that leads back to where one came from.
    fn way_back(&self) -> Icon {
        if self.language.starts_right() { icons::CHEVRON_RIGHT } else { icons::CHEVRON_LEFT }
    }

    /// The button for it at the start of a part of the panel. Whether it was clicked.
    fn back_button(&self, ui: &mut Ui, area: Rect) -> bool {
        let place = self.turn(area, rect(area.min.x, area.min.y, 32.0, 32.0));
        let r = spot(ui, "back", place, false);
        named(ui, &r, self.say(Word::Back));
        let color = ui.surface.text();
        ui.painter().icon(place.center(), 17.0, self.way_back(), color);
        r.clicked
    }

    /// The sign for what leads on.
    fn onward(&self) -> Icon {
        if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT }
    }

    /// The other side of an area, for languages that are read from the right.
    pub fn turn(&self, area: Rect, place: Rect) -> Rect {
        if !self.language.starts_right() {
            return place;
        }
        rect(area.min.x + area.max.x - place.max.x, place.min.y, place.width(), place.height())
    }

    /// One line of text that starts where the language starts.
    pub fn write(&self, ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color) {
        write(ui, place, text, style, color, if self.language.starts_right() { 1.0 } else { 0.0 });
    }

    /// Such a line with the name of something of ours.
    pub fn label(&self, ui: &mut Ui, place: Rect, text: &str, style: TextStyle, color: Color) {
        label(ui, place, text, style, color, if self.language.starts_right() { 1.0 } else { 0.0 });
    }

    /// `there` is 1 when the view has fully come.
    fn view(&mut self, view: View, ui: &mut Ui, there: f32) {
        type Draw = fn(&mut Shell, &mut Ui);
        let (name, padding, draw): (&str, Insets, Draw) = match view {
            // The compositor draws it from memory.
            View::Wallpaper => return,
            View::Clock if self.style.clock => return self.clock(ui),
            View::Clock => return,
            View::Icons => return self.show_icons(ui),
            View::Login => return self.log_in(ui),
            View::Overview => return self.overview(ui, there),
            View::Popups => return self.show_popups(ui),
            View::Bar if self.bars.now.is_upright() => ("bar", (6.0, 8.0).into(), Self::bar),
            View::Bar => ("bar", (8.0, 6.0).into(), Self::bar),
            View::Start => ("start", 16.0.into(), Self::start),
            View::Quick => ("quick", 16.0.into(), Self::quick),
            View::Card => ("card", 24.0.into(), Self::card),
            View::Page => ("page", page::EDGE.into(), Self::show_asked),
            View::Leave => ("leave", 24.0.into(), Self::show_leave),
            View::Choices => ("choices", 8.0.into(), Self::show_choices),
            View::Peek => ("peek", 10.0.into(), Self::show_peek),
            View::Settings => ("settings", 20.0.into(), Self::settings),
            View::Level => ("level", (18.0, 8.0).into(), Self::level),
            View::Emoji => ("emoji", 16.0.into(), Self::show_emoji),
            View::Sheet => ("sheet", 24.0.into(), Self::show_sheet),
            View::Run => ("run", 16.0.into(), Self::show_run),
            View::Clips => ("clips", 16.0.into(), Self::show_clips),
            View::Board => ("board", 10.0.into(), Self::show_board),
            View::Tray => ("tray", 8.0.into(), Self::show_tray_popup),
            View::Tip => ("tip", (12.0, 6.0).into(), Self::show_tip),
            View::Clicks => ("clicks", 8.0.into(), Self::show_clicks),
            View::Extra => ("extra", 16.0.into(), Self::show_extra),
            View::Thing(id) => return self.show_thing(ui, id),
        };
        let screen = room(ui);
        let place = screen.shrink(MARGIN);
        // A little rounder than the windows, which are smaller at their edge.
        let corners = self.style.corners as f32 * 4.0 / 3.0;
        // A bar can be larger than usual, with everything that is on it.
        let zoom = if view == View::Bar { self.bar_now().zoom() } else { 1.0 };
        let glass = self.glass(view, screen.size() * zoom);
        panel(ui, name, place, (corners, padding), |ui| {
            if let Some(glass) = &glass {
                glass.paint(ui, place, corners);
            }
            rim(ui, place, corners, self.dark);
            let area = ui.area();
            // Its switches do not move together, so that it is rolled where the keyboard on the screen
            // leaves too little room for them.
            let whole = self.size_in(view, f32::MAX).1 as f32 - screen.height() + area.height();
            let rolls = view == View::Quick && self.board.is_some() && !self.networks.is_open;
            if !rolls || whole <= area.height() {
                return draw(self, ui);
            }
            roll(ui, &Scroll::vertical(), area.height(), |ui| {
                let all = ui.allocate(vec2(area.width(), whole));
                ui.at(Id::new("all of it"), all, |ui| draw(self, ui));
            });
        });
    }

    /// What the person has chosen for the calendar, over what is usual in the language.
    pub fn follow_calendar(&mut self) {
        self.language.first_day = self.style.week_start.unwrap_or(self.language.usual_first_day);
        self.language.since_christ = self.style.since_christ;
    }

    pub fn toggle(&mut self, view: View) {
        self.open = if self.open == Some(view) { None } else { Some(view) };
        self.naming = None;
        if self.open == Some(View::Start) {
            self.begin_menu();
        } else if self.open == Some(View::Run) {
            self.begin_run();
        } else if self.open == Some(View::Clips) {
            self.begin_clips();
        } else if self.open == Some(View::Quick) {
            (self.reading, self.turned, self.media.due) = (false, 0, None);
            self.energy.is_open = false;
            self.networks.is_open = false;
            self.drives.is_shown = false;
            self.leave_day();
            self.read_agenda();
            self.look_at_prints();
            self.worker.ask("messages", messages, |shell, messages| shell.messages = messages);
            self.ask_quiet();
            self.listen();
        } else if self.open == Some(View::Settings) {
            // The last ones can still be on their way out.
            self.end_settings();
            self.listen();
            self.look_at_devices();
            self.read_settings();
        }
    }

    /// Some need a picture that has to be drawn first, which takes a moment.
    fn read_apps(&mut self) {
        self.read_apps_and(|_| {});
    }

    fn read_apps_and(&mut self, then: impl FnOnce(&mut Self) + Send + 'static) {
        let language = self.language.clone();
        self.worker.ask(
            "apps",
            move || (apps::installed(&language), crate::launchers::hidden(&language)),
            |shell, (apps, hidden)| {
                shell.apps = apps;
                shell.meet_apps(hidden);
                // An icon can have come with them.
                shell.strangers.borrow_mut().clear();
                // Nor does an open list have the same programs in it.
                shell.settings.listed = None;
                then(shell);
            },
        );
    }

    pub fn set_dark(&mut self, on: bool) {
        self.dark = on;
        self.tell_look();
        look::tell_programs(on, &self.style);
        self.follow_themes();
    }
}

pub fn run(words: &[&str]) {
    apps::start(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
}

pub fn theme(shell: &Shell) -> Theme {
    let mut theme = look::theme(shell.dark, &shell.style);
    theme.increase_contrast = shell.contrast;
    theme.reduce_motion = shell.still;
    theme
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::{FrameOutput, Viewport};
    use alovira::input::Event;

    /// Draws a view that has come as the desktop does, without a screen.
    pub(super) fn frame(shell: &mut Shell, ctx: &mut Context, view: View, events: Vec<Event>) -> FrameOutput {
        let (width, height) = match shell.size(view) {
            (0, height) => (1280, height.max(76)),
            size => size,
        };
        ctx.theme = theme(shell);
        let size = Viewport::new(vec2(width as f32, height as f32), 1.0);
        // No time goes by here, so that one that moves would never arrive.
        let still = std::mem::replace(&mut shell.still, true);
        let output = ctx.run(size, 0.0, events, |ctx| Ui::root(ctx, |ui| _ = shell.show(view, ui, false)));
        shell.still = still;
        output
    }

    /// One that tells what a screen reader would read.
    pub(super) fn listener() -> Context {
        let mut ctx = Context::default();
        ctx.set_accessibility(true);
        ctx
    }

    #[test]
    fn the_icon_of_an_unknown_window_is_looked_for_once() {
        let folder = std::env::temp_dir().join(format!("undora-stranger-{}.png", std::process::id()));
        // A name that is a path is found where it says.
        let window = Window { app: folder.to_string_lossy().into_owned(), ..Default::default() };
        std::fs::write(&folder, "").unwrap();
        let shell = Shell::default();
        assert_eq!(shell.app_of(&window).icon.as_ref(), Some(&folder));
        std::fs::remove_file(&folder).unwrap();
        assert_eq!(shell.app_of(&window).icon.as_ref(), Some(&folder));
    }

    #[test]
    fn every_view_hears_of_a_change_in_the_settings() {
        let mut shell = Shell::default();
        let mut last = shell.state();
        let mut is_told = |change: &dyn Fn(&mut Shell)| {
            change(&mut shell);
            let before = std::mem::replace(&mut last, shell.state());
            before != last
        };
        assert!(!is_told(&|_| {}));
        assert!(is_told(&|shell| shell.style.bar_date = false));
        assert!(is_told(&|shell| shell.style.half_days = true));
        assert!(is_told(&|shell| shell.contrast = true));
        assert!(is_told(&|shell| shell.volume = 0.5));
        // This changes nothing on the bar.
        assert!(!is_told(&|shell| shell.volume = 0.6));
    }

    #[test]
    fn the_clock_has_its_size_before_there_is_a_screen() {
        let size = Shell::default().size(View::Clock);
        assert_eq!(size, (420, 132));
        assert_eq!(size, Shell { screen: (1366, 768), ..Default::default() }.size(View::Clock));
    }
}
