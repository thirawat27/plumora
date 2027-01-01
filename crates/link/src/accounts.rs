//! Calendars on the internet, and how it goes with them.

use serde::{Deserialize, Serialize};

use crate::network::Secret;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accounts {
    pub all: Vec<Account>,
    /// The folder of the calendar into which new events come. Empty for the one that is only here.
    pub new_ones: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// What we call it. It never changes.
    pub id: String,
    /// Such as `https://cloud.example.org`.
    pub address: String,
    pub name: String,
    pub calendars: Vec<FarCalendar>,
    pub stand: AccountStand,
    /// When everything was the same on both sides last, in seconds since 1970.
    pub synced: Option<i64>,
    /// Nobody keeps the password here, so it has to be typed again after the next login.
    pub is_forgotten: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarCalendar {
    pub folder: String,
    pub name: String,
    pub is_used: bool,
    pub can_write: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountStand {
    #[default]
    Busy,
    Fine,
    /// The name or the password is wrong, or nobody has typed it since the login.
    Password,
    /// The keyring with the password is locked.
    Locked,
    /// Nobody answers. What is here can be read and changed all the same.
    Away,
    /// Nobody knows of a calendar at this address.
    NoCalendars,
    /// Something was changed here in a calendar that can only be read.
    ReadOnly,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountAct {
    /// Without an address the name is an email address, and the server is found by it.
    Add { address: String, name: String, password: Secret },
    /// Another one for this account. Without one the keyring is asked, and may ask for its own.
    Password { id: String, password: Option<Secret> },
    /// Whether this calendar is here as well.
    Use { id: String, folder: String, is: bool },
    /// Where the server is, if it was not found.
    Address { id: String, address: String },
    /// What is on the server stays there.
    Remove(String),
    /// New events come into the calendar with this folder.
    NewOnes(String),
    /// Looks at once whether there is something new.
    Now,
}
