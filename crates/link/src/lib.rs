//! How the parts of the desktop talk with the daemon: lines of JSON through a socket that only the same person can reach.

mod accounts;
mod bluetooth;
mod calendar;
mod casts;
mod clips;
mod crashes;
mod follower;
mod leave;
mod message;
mod music;
mod network;
mod notices;
mod place;
mod power;
mod providers;
mod session;
mod shots;
mod signs;
mod sound;
mod spent;
mod talk;
mod timers;
mod trace;
mod wire;
mod work;

pub use accounts::{Account, AccountAct, AccountStand, Accounts, FarCalendar};
pub use bluetooth::{BlueDevice, BlueWhy, Bluetooth, BluetoothAct, Question};
pub use calendar::{AlarmAct, CalendarAct, Days, Draft, EventId, Happening, Repeat, Ringing, Usage};
pub use casts::{
    Began, Cast, CastAct, CastDoes, CastKind, CastSource, CastTold, CastWanted, CastWish, Remembered, Stream, Uses,
    VideoWanted, VideoWhat,
};
pub use clips::{Clip, ClipAct, ClipWhat};
pub use crashes::{Crash, CrashAct, Ended};
pub use follower::Follower;
pub use leave::{Block, Leave, LeaveAct, NotLeft, SessionAct, WayOut, Ways, WhyNot};
pub use message::{Act, Ask, State, Told, Topic, VERSION};
pub use music::{Music, MusicAct, Place};
pub use network::{
    Failed, Guard, Hotspot, Net, NetId, Network, NetworkAct, Radio, Secret, Stand, Target, Trouble, Tunnel, Way, Why,
};
pub use notices::{Button, Notice, NoticeAct, NoticeStand, Reply, Sender, Weight};
pub use place::{own_session, session_socket, socket};
pub use power::{Battery, Flow, Kind, Light, Plan, Power, PowerAct, Thing};
pub use providers::{Provider, domain};
pub use session::{Asker, CastAsked, CastHears, CastSays, ShotAsked, ask_session, ask_shot, hear_session};
pub use shots::{ShotDone, ShotTo, ShotWanted, ShotWhat};
pub use signs::{Badge, Drawn, Line, Mark, Pixels, Sign, SignAct, SignMenu};
pub use sound::{Device, Level, Player, Sound, SoundAct, Source};
pub use spent::{Begun, Spender, Spending, Spent};
pub use talk::Talk;
pub use timers::{Timer, TimerAct};
pub use trace::{Frame, ScreenTimes};
pub use wire::{Lines, line};
pub use work::WorkAct;
