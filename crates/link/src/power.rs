//! Where the computer gets its energy, and the batteries of what belongs to it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Power {
    /// All of the computer together, or the UPS where that is all there is.
    pub battery: Option<Battery>,
    /// Mice, headsets and whatever else has a battery of its own.
    pub things: Vec<Thing>,
    pub keys: Option<Light>,
    pub plan: Option<Plan>,
    /// Those that one can choose, the thriftiest first.
    pub plans: Vec<Plan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    /// In percent.
    pub level: u8,
    pub flow: Flow,
    /// Until it is full or empty, if that can be said.
    pub minutes: Option<u32>,
    /// With an empty UPS the computer goes off at once, also when it sleeps.
    pub is_ups: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Flow {
    Fills,
    Drains,
    /// It is full, or waits.
    Rests,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    pub kind: Kind,
    /// What it calls itself, which can be nothing.
    pub name: String,
    pub level: u8,
    pub fills: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Ups,
    Mouse,
    Keyboard,
    Phone,
    Tablet,
    Game,
    Pen,
    Headset,
    Speaker,
    Other,
}

/// How bright something is, in steps. Many keyboards have only two or three, others have hundreds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    pub now: u32,
    pub most: u32,
}

/// What counts more: a battery that lasts, or a computer that is fast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Plan {
    Saver,
    Balanced,
    Fast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PowerAct {
    /// So much light below the keys.
    Keys(u32),
    Plan(Plan),
}
