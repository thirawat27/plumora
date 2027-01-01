//! Logging out, switching off and sleeping.

use serde::{Deserialize, Serialize};

use crate::casts::CastWanted;
use crate::shots::ShotWanted;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Leave {
    /// Nobody sees or uses anything until somebody has shown who they are.
    Lock,
    Sleep,
    /// What is open goes to the disk, and the computer off.
    Hibernate,
    LogOut,
    Restart,
    Off,
}

impl Leave {
    /// Whether the session does it, so that it needs nothing of the computer.
    pub const fn is_of_session(self) -> bool {
        matches!(self, Self::Lock | Self::LogOut)
    }

    /// Whether all programs end with it.
    pub const fn ends_programs(self) -> bool {
        matches!(self, Self::LogOut | Self::Restart | Self::Off)
    }
}

/// How somebody can leave now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ways {
    /// The number of the last [`LeaveAct::Look`] that this answers, or 0.
    pub look: u32,
    /// What the computer can do. What is of the session is not among them.
    pub all: Vec<WayOut>,
    /// Who does not want it.
    pub blocks: Vec<Block>,
    /// It can hibernate out of its sleep when the battery is nearly empty.
    #[serde(default)]
    pub sleeps_deep: bool,
    pub failed: Option<NotLeft>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WayOut {
    pub leave: Leave,
    /// Somebody may be asked for a password first.
    pub asks: bool,
}

/// A program that is at work, such as one that writes a disc.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    /// Its name, and what it does, as it says it.
    pub who: String,
    pub why: String,
    pub sleep: bool,
    pub off: bool,
}

impl Block {
    pub const fn is_against(&self, leave: Leave) -> bool {
        match leave {
            Leave::Sleep | Leave::Hibernate => self.sleep,
            Leave::Restart | Leave::Off => self.off,
            Leave::Lock | Leave::LogOut => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotLeft {
    pub leave: Leave,
    pub why: WhyNot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhyNot {
    NotAllowed,
    /// A program has begun something meanwhile.
    Blocked,
    /// The computer has no such thing.
    Unable,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LeaveAct {
    /// Looks once more how somebody can leave, and says it with this number.
    Look(u32),
    /// Does it now, without a look at what is open. `anyway` is also against those who block it.
    Go { leave: Leave, anyway: bool },
}

/// To `plumora-session`, which has a socket of its own: it also hears when the daemon does not run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionAct {
    /// Ends the session, and with it all windows.
    End,
    /// Locks the screens. The answer comes when nobody sees anything else any more. `away` is when nobody was there: then
    /// whoever comes back soon may need no password.
    Lock { away: bool },
    /// Starts all parts of the desktop anew. The window manager goes on, and with it all windows.
    Restart,
    /// Takes a picture of the screen. The answer comes when somebody is done with it, and is a [`ShotDone`].
    ///
    /// [`ShotDone`]: crate::ShotDone
    Shot(ShotWanted),
    /// Shows a screen or a window to somebody, or makes a video of it. What is said after it are
    /// [`CastTold`](crate::CastTold) in the one direction and [`CastDoes`](crate::CastDoes) in the other.
    Cast(CastWanted),
}
