//! What the computer plays on and what it hears with, and the programs that do either.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sound {
    pub outputs: Vec<Device>,
    pub inputs: Vec<Device>,
    /// The programs that play something.
    pub players: Vec<Player>,
    /// The names of the programs that listen to a microphone.
    pub listeners: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// The same at every start.
    pub id: String,
    /// For people.
    pub name: String,
    pub level: Level,
    /// All use this one that do not want another.
    pub is_chosen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub number: u32,
    /// By which its icon may be found.
    pub program: String,
    pub name: String,
    /// What it plays.
    pub title: String,
    pub level: Level,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Level {
    /// In percent. More than 100 is louder than the device can do well.
    pub loud: u16,
    pub is_silent: bool,
}

impl Sound {
    /// Whether there is a microphone, and none of them hears anything.
    pub fn is_deaf(&self) -> bool {
        !self.inputs.is_empty() && self.inputs.iter().all(|input| input.level.is_silent)
    }
}

/// Something that has a level.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Output(String),
    Input(String),
    Player(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SoundAct {
    /// From now on all use this device.
    Choose(Source),
    Loud(Source, u16),
    Silent(Source, bool),
    /// Whether any microphone hears something. Without a word it is the other way than now.
    Hear(Option<bool>),
}
