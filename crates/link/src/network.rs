//! What connects the computer with others, and the networks that it could join.

use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    /// Whether anybody knows how the networks are.
    pub is_there: bool,
    pub way: Option<Way>,
    /// Nothing connects the computer yet, but something is about to.
    pub begins: bool,
    pub trouble: Option<Trouble>,
    /// The page that wants something first. Any page would do, but this one is asked for already.
    #[serde(default)]
    pub login: Option<String>,
    /// There is none in a computer without Wi-Fi.
    pub radio: Option<Radio>,
    /// Whether the one for mobile networks is on. Nothing without a modem.
    #[serde(default)]
    pub mobile: Option<bool>,
    /// Those that can be heard, the one that is used first.
    pub nets: Vec<Net>,
    pub tunnels: Vec<Tunnel>,
    /// There is none where the radio cannot do it.
    pub hotspot: Option<Hotspot>,
    /// What somebody wanted last, if it did not work.
    pub failed: Option<Failed>,
}

/// By what the computer is connected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    Cable,
    Radio {
        name: String,
        /// How well it is heard, from 0 to 3.
        step: u8,
    },
    Mobile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trouble {
    /// A web page wants something first.
    Portal,
    NoInternet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Radio {
    pub is_on: bool,
    /// Whether a switch at the computer itself lets it be on.
    pub is_allowed: bool,
}

/// A Wi-Fi network, whatever number of senders it has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Net {
    pub id: NetId,
    pub name: String,
    pub step: u8,
    pub stand: Stand,
    /// It was used before, and needs no password any more.
    pub is_known: bool,
}

/// Two networks can have one name, and the open one is hardly by those who have the other.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetId {
    /// Its name as it is sent, which can be any bytes.
    pub name: Vec<u8>,
    pub guard: Guard,
}

/// How a network lets somebody in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Guard {
    #[default]
    Open,
    Password,
    /// With an account, as in companies.
    Company,
    /// WEP, which protects nothing.
    Old,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stand {
    On,
    Begins,
    #[default]
    Off,
}

/// A VPN.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tunnel {
    pub id: String,
    pub name: String,
    pub stand: Stand,
}

/// Others go online through this computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotspot {
    /// Nothing before the first time.
    pub name: Option<String>,
    pub stand: Stand,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    pub what: Target,
    pub why: Why,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Net(NetId),
    Tunnel(String),
    Hotspot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    WrongPassword,
    /// The password may be wrong, but it may also be too far away.
    Refused,
    NoAddress,
    TooFar,
    NotAllowed,
    /// It needs more than a password.
    NeedsSettings,
    /// Others would get no address from this computer.
    CannotShare,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NetworkAct {
    /// Whether the radio is on.
    Radio(bool),
    /// The same for mobile networks.
    Mobile(bool),
    /// Listens for networks once more.
    Search,
    /// One that nobody hears is one that hides. A known one only needs a password if it has a new one.
    Join {
        net: NetId,
        password: Option<Secret>,
    },
    Tunnel(String),
    /// Lets others go online through this computer, with a new name and password or with those from before.
    Share(Option<(String, Secret)>),
    /// What is on is on no longer.
    Leave(Target),
    /// Its password is not kept any more.
    Forget(NetId),
}

/// It can be passed on, but nobody reads it in what the programs say of themselves.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("(secret)")
    }
}
