//! What somebody has copied.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    /// It has this one as long as it is there, and no other gets it later.
    pub number: u32,
    /// When it was copied, in seconds since 1970.
    pub time: i64,
    pub what: ClipWhat,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClipWhat {
    Text {
        /// How it begins, in one line.
        start: String,
        /// How many letters it has.
        long: u32,
    },
    Picture {
        size: (u32, u32),
        /// A file in the memory of the computer, as PNG.
        file: PathBuf,
    },
    /// Such as a password: that there was one, but not what it was.
    Secret,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClipAct {
    /// Then it is what gets pasted.
    Take(u32),
    Forget(u32),
    ForgetAll,
}
