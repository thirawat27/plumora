//! What is connected without a cable, and what could be.

use serde::{Deserialize, Serialize};

use crate::power::Kind;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bluetooth {
    /// Whether somebody looks after it at all.
    pub is_there: bool,
    /// Whether the computer has it, and it is on. Nothing without it.
    pub is_on: Option<bool>,
    /// Whether it listens for new devices.
    pub searches: bool,
    /// Those that it knows, and then those that it hears.
    pub devices: Vec<BlueDevice>,
    /// The one that is about to be connected.
    pub begins: Option<String>,
    pub asks: Option<Question>,
    /// What came of the last one that somebody wanted, if it was nothing.
    pub failed: Option<BlueWhy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueDevice {
    /// Its address, which stays the same.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub is_known: bool,
    pub is_on: bool,
    /// In percent.
    pub level: Option<u8>,
}

/// What a new device wants to know, so that nobody else can be in between.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Question {
    /// Whether it shows the same number.
    Same(String),
    /// Somebody has to type this there.
    Type(String),
    /// Somebody has to type here what it shows, or what its manual says.
    Tell,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BlueWhy {
    /// It said no, or the number was wrong.
    Refused,
    /// It is off or too far away.
    Away,
    /// A switch or the airplane mode keeps it off.
    Blocked,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BluetoothAct {
    Radio(bool),
    /// It ends by itself after a while.
    Search(bool),
    /// Connects this one, and makes it known first if it is new.
    Join(String),
    Leave(String),
    Forget(String),
    /// To the question. Nothing is no.
    Answer(Option<String>),
}
