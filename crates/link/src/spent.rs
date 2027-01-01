//! What the programs have needed since the login, and how long those took that began with it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Spender {
    /// With this id.
    Program(String),
    /// One without a name of its own, by what it calls itself.
    Other(String),
    Desktop,
    /// What runs for other users, mostly services.
    System,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spending {
    pub of: Spender,
    /// How long it has worked, in thousandths of a second. With several cores it can be more than has gone by.
    pub processor: u64,
    /// The most that it had at once, in bytes.
    pub memory: u64,
    /// In bytes, from the disks and to them.
    pub read: u64,
    pub written: u64,
}

/// A program that has begun with the login.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Begun {
    pub program: String,
    pub name: String,
    /// How long it took until its window was there, in thousandths of a second. Many have none.
    pub window: Option<u64>,
    /// How long it has worked in the time that was measured.
    pub processor: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spent {
    /// When it was begun to count, in seconds since 1970.
    pub since: i64,
    /// Those that have worked the most come first.
    pub all: Vec<Spending>,
    pub begun: Vec<Begun>,
    /// For how many seconds those of the login were measured. 0 as long as that goes on, and when there was none.
    pub measured: u32,
}
