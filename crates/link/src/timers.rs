//! Timers that somebody has set.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    /// It has this one as long as it runs, and no other gets it later.
    pub number: u32,
    /// What it is for, or how long it was to be. For people, in their language.
    pub name: String,
    /// When it is over, in seconds since 1970.
    pub end: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TimerAct {
    Begin {
        seconds: u32,
        name: String,
        /// What the notice says then. The daemon speaks no language itself.
        title: String,
    },
    Stop(u32),
    StopAll,
}
