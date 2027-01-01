//! What every page needs: the words, the settings, and how the computer is.

use alovira::{Rect, TextStyle, Ui, Weight, vec2};
use plumora_busy::Of;
use plumora_files::Disk;
use plumora_look::link::{
    Accounts, Act, Bluetooth, Crash, Light, Network, NoticeStand, Power, Sound, Spent, State, Usage,
};
use plumora_look::programs::{Kind, Startup};
use plumora_look::settings::{Choice, Setting, Switch, Text};
use plumora_look::surface::Monitor;
use plumora_look::{Desktop, layout, told_heading, told_text};
use plumora_why::About;

use crate::account::New;
use crate::alarm::Edited;
use crate::cleaning::Cleaning;
use crate::clock::Clock;
use crate::disks::Folders;
use crate::edited::Entries;
use crate::fingers::{Fingers, Learning};
use crate::firewall::Firewall;
use crate::invite::Invite;
use crate::moving::Moving;
use crate::people::{Form, Person};
use crate::phones::Phone;
use crate::printers::Printers;
use crate::rights::Rights;
use crate::scan::{Found, Reader, Unread};
use crate::service::Service;
use crate::shares::Share;
use crate::thunder::Thing;
use crate::tint;
use crate::tokens::Tokens;
use crate::under::Under;

/// Layouts of keyboards: their names for the system, such as `us(dvorak)`, and for people.
pub type Layouts = Vec<(String, String)>;

/// What the page of the screens knows of them.
#[derive(Default)]
pub struct Screens {
    pub all: Vec<Monitor>,
    pub read: Option<f64>,
    /// Until when somebody can keep what was chosen last.
    pub until: Option<f64>,
    pub colors: Option<tint::Known>,
}

/// Keys that are to be pressed, for something that the window manager does.
#[derive(Clone)]
pub struct Asked {
    pub does: String,
    pub keys: Option<String>,
}

/// How far somebody is who joins a network with its code.
#[derive(Default)]
pub enum Scan {
    #[default]
    No,
    Reads {
        reader: Reader,
        is_camera: bool,
    },
    /// Where the picture is, as far as somebody has typed it.
    Picture(String),
    /// Somebody is asked first.
    Found(Found),
    /// Why there is no network, and whether it came from the camera.
    Not(Unread, bool),
}

/// Nothing of that what the daemon has not told yet.
#[derive(Default)]
pub struct Computer {
    pub network: Option<Network>,
    pub bluetooth: Option<Bluetooth>,
    /// What somebody types for a new device.
    pub answer: String,
    pub sound: Option<Sound>,
    pub power: Option<Power>,
    pub screen: Option<Light>,
    /// It can hibernate out of its sleep.
    pub sleeps_deep: bool,
    /// Who sends notices, and who shows them.
    pub notices: Option<NoticeStand>,
    /// The Wi-Fi network whose password somebody types, and what is typed.
    pub asked: Option<(plumora_look::link::NetId, String)>,
    /// The network whose code is shown.
    pub invite: Option<Invite>,
    /// The network for which somebody chooses what changes there.
    pub place: Option<String>,
    /// The name and the password of a new hotspot.
    pub hotspot: Option<[String; 2]>,
    /// The same of a network that hides.
    pub veiled: Option<[String; 2]>,
    pub scan: Scan,
    /// The layouts of keyboards that there are, and the themes by what they have.
    pub layouts: Option<Layouts>,
    pub themes: std::collections::HashMap<String, Vec<String>>,
    /// The fonts, once somebody has seen the page.
    pub fonts: Option<Vec<String>>,
    /// Whether programs of GTK can be told how to look.
    pub has_gsettings: Option<bool>,
    pub monitors: Screens,
    /// What somebody presses keys for now.
    pub keys: Option<Asked>,
    /// The keys that were taken from something else last, and from what.
    pub told: Option<(String, String)>,
    /// The programs that start with the login, and when that was read.
    pub startup: Option<(f64, Vec<Startup>)>,
    /// The kinds of files that programs open, and what somebody types to find one.
    pub kinds: Option<Vec<Kind>>,
    pub wanted_kind: String,
    pub entries: Entries,
    /// The disks, and when they were read.
    pub disks: Option<(f64, Vec<Disk>)>,
    pub folders: Option<Folders>,
    /// What is old, by the days that are chosen now.
    pub cleaning: Option<Cleaning>,
    /// What runs.
    pub busy: Option<plumora_busy::Watch>,
    /// What the system says of the network and the sound, and a program that somebody is asked to end.
    pub under: Option<Service<Under>>,
    pub ending: Option<(About, Of)>,
    pub clock: Option<Service<Clock>>,
    /// What somebody types for the time.
    pub typed_time: Option<String>,
    pub zones: Option<Vec<String>>,
    /// The alarm that somebody makes or changes.
    pub alarm: Option<Edited>,
    /// The calendars on the internet. Nothing until the daemon has told it.
    pub accounts: Option<Accounts>,
    pub new_account: Option<New>,
    /// Somebody is asked whether this one is to go.
    pub leaving_account: Option<String>,
    /// What somebody types for this one.
    pub account_password: Option<(String, String)>,
    pub account_address: Option<(String, String)>,
    /// How long the screen was used today, if that is counted.
    pub usage: Option<Usage>,
    /// The programs that have ended by themselves, and the number of the one whose details are shown.
    pub crashes: Vec<Crash>,
    pub opened_crash: Option<u32>,
    /// What the programs of the login have needed until they were there.
    pub spent: Spent,
    pub people: Option<Service<Vec<Person>>>,
    pub form: Option<Form>,
    /// Nothing without a reader.
    pub fingers: Option<Service<Option<Fingers>>>,
    /// The finger that is shown to it now, and the place of the one that somebody chooses.
    pub learning: Option<Learning>,
    pub finger: usize,
    /// Security keys, and the PIN that somebody types for a new one.
    pub tokens: Option<Service<Tokens>>,
    pub pin: String,
    pub firewall: Option<Service<Firewall>>,
    /// Nothing without such a socket.
    pub thunder: Option<Service<Option<Vec<Thing>>>>,
    /// What programs in a box may do.
    pub rights: Option<Service<Rights>>,
    /// The programs that have a camera open now.
    pub camera: Vec<String>,
    /// Whether all radios are off. Nothing without any.
    pub airplane: Option<bool>,
    pub phones: Option<Service<Vec<Phone>>>,
    pub printers: Option<Service<Printers>>,
    /// The name and the address of a new one.
    pub new_printer: Option<[String; 2]>,
    /// The name of one that Windows shares, and where it is.
    pub new_share: Option<(String, Share)>,
    /// The languages that are installed: their names for the system, and for people.
    pub languages: Option<Vec<(String, String)>>,
    /// The one before somebody has chosen another in the welcome.
    pub language_before: Option<String>,
    /// The file with all settings that somebody writes or opens.
    pub moving: Option<Moving>,
    pub about: Option<Vec<(&'static str, String)>>,
}

impl Computer {
    pub fn hear(&mut self, state: State) {
        match state {
            State::Network(network) => self.network = Some(network),
            State::Bluetooth(bluetooth) => self.bluetooth = Some(bluetooth),
            State::Sound(sound) => self.sound = Some(sound),
            State::Power(power) => self.power = Some(power),
            State::NoticeStand(stand) => self.notices = Some(stand),
            State::Usage(usage) => self.usage = usage,
            State::Accounts(accounts) => self.accounts = Some(accounts),
            State::Crashes(crashes) => self.crashes = crashes,
            State::Spent(spent) => self.spent = spent,
            State::Ways(ways) => self.sleeps_deep = ways.sleeps_deep,
            State::Camera(camera) => self.camera = camera,
            State::Airplane(is) => self.airplane = is,
            State::Screen(light) => self.screen = light,
            _ => {}
        }
    }
}

pub struct Here<'a> {
    pub desktop: &'a mut Desktop,
    pub computer: &'a mut Computer,
    pub mark: Option<&'static str>,
    pub is_mirrored: bool,
    /// The next row is the first one of its card.
    pub is_first: bool,
}

impl Here<'_> {
    pub fn say(&self, english: &str) -> String {
        self.desktop.words.say(english).to_string()
    }

    pub fn fill(&self, english: &str, values: &[(&str, &str)]) -> String {
        self.desktop.words.fill(english, values)
    }

    pub fn act(&mut self, act: Act) {
        self.desktop.act(act);
    }

    fn set(&mut self, name: &str, word: String) {
        self.act(Act::Set { name: name.into(), word });
    }

    pub fn set_switch(&mut self, setting: &Setting<Switch>, is: bool) {
        self.set(setting.name, is.to_string());
    }

    pub fn set_text(&mut self, setting: &Setting<Text>, is: &str) {
        self.set(setting.name, is.into());
    }

    /// `place` is one of the words that the setting can be.
    pub fn set_choice<T>(&mut self, setting: &Setting<Choice<T>>, place: usize) {
        if let Some((word, _)) = setting.kind.0.get(place) {
            self.set(setting.name, (*word).into());
        }
    }

    /// `word` is as in the file with the settings.
    pub fn set_written(&mut self, name: &str, word: String) {
        self.set(name, word);
    }

    pub fn title(&self, ui: &mut Ui, text: &str) {
        let style = TextStyle::new(22.0).weight(Weight::Bold).max_lines(1);
        self.line(ui, text, &style, false, 42.0);
    }

    /// Above a card.
    pub fn heading(&self, ui: &mut Ui, text: &str) {
        let style = TextStyle::new(15.5).weight(Weight::Bold).max_lines(1);
        // Nearer to what it is about than to what is above it.
        ui.space(10.0);
        let place = self.line(ui, text, &style, false, 30.0);
        told_heading(ui, ("heading", text), place, text);
    }

    /// The same in the language of the desktop.
    pub fn part(&self, ui: &mut Ui, english: &str) {
        self.heading(ui, self.desktop.words.say(english));
    }

    /// A few words about a card.
    pub fn note(&self, ui: &mut Ui, text: &str) {
        let style = TextStyle::new(13.0);
        let place = self.line(ui, text, &style, true, 0.0);
        told_text(ui, ("note", text), place, text);
    }

    fn line(&self, ui: &mut Ui, text: &str, style: &TextStyle, is_quiet: bool, high: f32) -> Rect {
        let wide = ui.available_width();
        let text = layout(ui, text, style, Some(wide));
        let place = ui.allocate(vec2(wide, high.max(text.size.y + 6.0)));
        let left = if self.is_mirrored { place.max.x - text.size.x } else { place.min.x };
        let ink = if is_quiet { ui.surface.secondary() } else { ui.surface.text() };
        ui.painter().text(vec2(left, place.center().y - 0.5 * text.size.y), &text, ink);
        place
    }
}
