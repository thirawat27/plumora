//! What is said. Both sides come from the same package, but after an update an old bar may still talk with a new daemon.
//! So whatever changes here that an old one would misunderstand needs a new `VERSION`.

use serde::{Deserialize, Serialize};

use crate::accounts::{AccountAct, Accounts};
use crate::bluetooth::{Bluetooth, BluetoothAct};
use crate::calendar::{AlarmAct, CalendarAct, Days, Happening, Ringing, Usage};
use crate::casts::{Cast, CastAct};
use crate::clips::{Clip, ClipAct};
use crate::crashes::{Crash, CrashAct};
use crate::leave::{Leave, LeaveAct, Ways};
use crate::music::{Music, MusicAct};
use crate::network::{Network, NetworkAct};
use crate::notices::{Notice, NoticeAct, NoticeStand};
use crate::power::{Light, Power, PowerAct};
use crate::signs::{Badge, Sign, SignAct, SignMenu};
use crate::sound::{Sound, SoundAct};
use crate::spent::Spent;
use crate::timers::{Timer, TimerAct};
use crate::trace::{Frame, ScreenTimes};
use crate::work::WorkAct;

pub const VERSION: u32 = 2;

/// To the daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ask {
    /// The first thing that is said.
    Hello(u32),
    /// Tell how these are, now and whenever they change.
    Follow(Vec<Topic>),
    /// The answer has the same number.
    Act(u64, Act),
    /// This goes on for as long as whoever says it stays connected, or until it says something else.
    Cast(Cast),
}

/// Something that the daemon does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Act {
    /// Sets the setting of this name to what somebody typed.
    Set {
        name: String,
        word: String,
    },
    /// The same, but if nobody says [`Keep`](Self::Keep) within so many seconds, it is again as before.
    Try {
        name: String,
        word: String,
        seconds: u32,
    },
    /// What was tried last is good.
    Keep,
    /// It is not, and nobody has to wait.
    GoBack,
    /// Back to the usual.
    Forget {
        name: String,
    },
    /// With the sign that has this number.
    Sign {
        number: u32,
        does: SignAct,
    },
    Power(PowerAct),
    Sound(SoundAct),
    Network(NetworkAct),
    Bluetooth(BluetoothAct),
    /// All radios off, or as they were before. Without a word it does whatever is not so now.
    Airplane(Option<bool>),
    Notice(NoticeAct),
    Clip(ClipAct),
    Timer(TimerAct),
    Calendar(CalendarAct),
    Alarm(AlarmAct),
    Account(AccountAct),
    /// The window of this program is used now. Without a name it is none.
    Using(String),
    Music(MusicAct),
    Crash(CrashAct),
    /// Starts the program with this id, or with a word for what it does, as the start menu does.
    Start(String),
    /// Starts all that belongs to the login.
    Startup,
    /// Looks again at what the programs have needed, because somebody wants to see it.
    Spend,
    /// The screen of the computer itself, so bright.
    Screen(u32),
    /// Tells whoever follows the frames about this one.
    Frame(Frame),
    /// The same about what the window manager does.
    Times(Vec<ScreenTimes>),
    /// Shows this page of the settings if they are open, and fails if they are not.
    Page(String),
    /// Brings the window of this program to the front.
    Raise(String),
    /// Opens the start menu on the screen of this name, or closes it.
    Menu(Option<String>),
    /// Shows how somebody can leave, or begins with this one at once.
    Leave(Option<Leave>),
    Leaving(LeaveAct),
    /// Switches to another set of work, or shows them. It fails when there is no start menu.
    Work(WorkAct),
    /// Opens the window again that was closed last. It fails when there is no start menu.
    Reopen,
    /// Shows all windows at once, or stops that. It fails when there is no start menu.
    Overview,
    /// Opens the shelf for things on their way, or closes it. It fails when there is no wallpaper.
    Shelf,
    /// Opens the control panel, or closes it. It fails when there is no bar.
    Panel,
    /// Opens the keyboard on the screen, closes it, or does whatever it is not now. It fails when there is no bar.
    Keypad(Option<bool>),
    /// It fails when nothing is shown to anybody.
    Cast(CastAct),
}

/// From the daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Told {
    Hello(u32),
    State(State),
    /// Whether it was done, or why not.
    Answer(u64, Result<(), String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Topic {
    Settings,
    Signs,
    SignMenu,
    Badges,
    Power,
    Sound,
    Network,
    Bluetooth,
    /// Those that pop up.
    Popups,
    /// All that are kept.
    Notices,
    NoticeStand,
    Clips,
    Timers,
    Days,
    Coming,
    Accounts,
    Ringing,
    Usage,
    Screen,
    /// Whether anybody follows the frames.
    Traced,
    Frames,
    Page,
    Raise,
    Menu,
    Leave,
    Ways,
    Work,
    Music,
    Crashes,
    Spent,
    Reopen,
    Overview,
    Shelf,
    Panel,
    Keypad,
    Tablet,
    Camera,
    Airplane,
    Casts,
    CastAct,
}

/// How something is, always all of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// The file with the settings as it is now.
    Settings(String),
    /// In the order in which they came.
    Signs(Vec<Sign>),
    /// The one that is open.
    SignMenu(Option<SignMenu>),
    Badges(Vec<Badge>),
    Power(Power),
    Sound(Sound),
    Network(Network),
    Bluetooth(Bluetooth),
    /// Those that are on the screen now, the oldest first.
    Popups(Vec<Notice>),
    /// Those that nobody has closed yet, also when they are on the screen, the oldest first.
    Notices(Vec<Notice>),
    NoticeStand(NoticeStand),
    /// What has been copied, the newest first.
    Clips(Vec<Clip>),
    /// Those that run, the next one to be over first.
    Timers(Vec<Timer>),
    /// Those that somebody looks at.
    Days(Days),
    /// The next events, and those that take place now.
    Coming(Vec<Happening>),
    /// The calendars on the internet.
    Accounts(Accounts),
    /// The alarms that ring now, the last one first.
    Ringing(Vec<Ringing>),
    /// Nothing as long as nobody wants to know it.
    Usage(Option<Usage>),
    /// Nothing for a computer without a screen of its own.
    Screen(Option<Light>),
    Traced(bool),
    /// Only this one: nobody keeps those before.
    Frame(Frame),
    Times(Vec<ScreenTimes>),
    Page(String),
    Raise(String),
    /// On which screen the start menu is open. The name is empty where nobody knows it.
    Menu(Option<String>),
    /// Somebody wants to leave.
    Leave(Option<Leave>),
    Ways(Ways),
    /// Somebody wants another set of work.
    Work(WorkAct),
    /// Nothing when no program plays.
    Music(Option<Music>),
    /// The programs that have ended by themselves, the newest first.
    Crashes(Vec<Crash>),
    /// Once in a while, and when somebody asks for it.
    Spent(Spent),
    /// Somebody wants to have the window again that was closed last.
    Reopen,
    /// Somebody wants to see all windows at once, or no longer.
    Overview,
    /// Somebody wants to open the shelf, or to close it.
    Shelf,
    /// Somebody wants to open the control panel, or to close it.
    Panel,
    /// The same with the keyboard on the screen.
    Keypad(Option<bool>),
    /// Whether the computer is used with fingers and without a keyboard.
    Tablet(bool),
    /// The names of the programs that have a camera open. One that nobody knows has an empty name.
    Camera(Vec<String>),
    /// What others see of the screens now, and the videos that are made.
    Casts(Vec<Cast>),
    /// Somebody wants something of one of them.
    CastAct(CastAct),
    /// Whether all radios are off because somebody wanted that. Nothing for a computer without any.
    Airplane(Option<bool>),
}

impl State {
    pub const fn topic(&self) -> Topic {
        match self {
            Self::Settings(_) => Topic::Settings,
            Self::Signs(_) => Topic::Signs,
            Self::SignMenu(_) => Topic::SignMenu,
            Self::Badges(_) => Topic::Badges,
            Self::Power(_) => Topic::Power,
            Self::Sound(_) => Topic::Sound,
            Self::Network(_) => Topic::Network,
            Self::Bluetooth(_) => Topic::Bluetooth,
            Self::Popups(_) => Topic::Popups,
            Self::Notices(_) => Topic::Notices,
            Self::NoticeStand(_) => Topic::NoticeStand,
            Self::Clips(_) => Topic::Clips,
            Self::Timers(_) => Topic::Timers,
            Self::Days(_) => Topic::Days,
            Self::Coming(_) => Topic::Coming,
            Self::Accounts(_) => Topic::Accounts,
            Self::Ringing(_) => Topic::Ringing,
            Self::Usage(_) => Topic::Usage,
            Self::Screen(_) => Topic::Screen,
            Self::Traced(_) => Topic::Traced,
            Self::Frame(_) | Self::Times(_) => Topic::Frames,
            Self::Page(_) => Topic::Page,
            Self::Raise(_) => Topic::Raise,
            Self::Menu(_) => Topic::Menu,
            Self::Leave(_) => Topic::Leave,
            Self::Ways(_) => Topic::Ways,
            Self::Work(_) => Topic::Work,
            Self::Music(_) => Topic::Music,
            Self::Crashes(_) => Topic::Crashes,
            Self::Spent(_) => Topic::Spent,
            Self::Reopen => Topic::Reopen,
            Self::Overview => Topic::Overview,
            Self::Shelf => Topic::Shelf,
            Self::Panel => Topic::Panel,
            Self::Keypad(_) => Topic::Keypad,
            Self::Tablet(_) => Topic::Tablet,
            Self::Camera(_) => Topic::Camera,
            Self::Airplane(_) => Topic::Airplane,
            Self::Casts(_) => Topic::Casts,
            Self::CastAct(_) => Topic::CastAct,
        }
    }
}
