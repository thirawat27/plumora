//! The messages that programs send, such as that somebody has written.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::signs::Drawn;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub number: u32,
    /// Another one when the program has put something else in its place.
    pub turn: u32,
    /// When it came, in seconds since 1970.
    pub time: i64,
    pub from: Sender,
    pub title: String,
    /// In lines, and without marks.
    pub text: String,
    /// What its program gives as its own icon, or as one for this.
    pub icon: Drawn,
    /// What it is about, such as the face of who has written.
    pub picture: Option<Drawn>,
    pub weight: Weight,
    /// How far something is, in percent.
    pub done: Option<u8>,
    /// Without that for the notice as a whole.
    pub buttons: Vec<Button>,
    /// Its program wants to hear of a click on the notice itself.
    pub opens: bool,
    pub reply: Option<Reply>,
    /// Of one of the desktop itself: a file that a click opens, or its folder.
    #[serde(default)]
    pub file: Option<PathBuf>,
    /// It comes without a sound, such as when its program has one of its own.
    #[serde(default)]
    pub is_silent: bool,
}

/// Who has sent it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sender {
    /// The name of its desktop file without the end, or else what it calls itself. The settings know it by this.
    pub program: String,
    /// What it calls itself.
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Weight {
    Light,
    #[default]
    Usual,
    /// Somebody has to see it.
    Urgent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    /// What its program calls it.
    pub name: String,
    pub text: String,
}

impl Button {
    /// The name that stands for the notice as a whole.
    pub const WHOLE: &str = "default";
}

/// Somebody can write an answer at once. What its program does not say is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    /// The button that opens the field.
    pub button: String,
    /// Stands in the empty field.
    pub hint: String,
    /// The button that sends it.
    pub send: String,
}

/// What there is to know beside the notices themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeStand {
    /// Programs send them to us, and not to somebody else who has taken them.
    pub is_ours: bool,
    /// Nobody wants to be disturbed now.
    pub is_quiet: bool,
    /// Who has sent something since the login.
    pub senders: Vec<Sender>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NoticeAct {
    /// One of the desktop itself.
    Show {
        title: String,
        text: String,
        /// Then it stays until somebody closes it, and comes also when nobody wants to be disturbed.
        #[serde(default)]
        is_urgent: bool,
        /// A picture of the desktop itself, such as `timer`, or nothing.
        #[serde(default)]
        icon: String,
        /// A picture on the disk that it is about, which a click opens.
        #[serde(default)]
        file: Option<PathBuf>,
    },
    /// Its program hears that somebody has seen it.
    Close(u32),
    CloseAll,
    /// Brings back what was closed last.
    Back,
    /// The name of a button, and what lets the window of the program come to the front.
    Choose {
        number: u32,
        button: String,
        token: Option<String>,
    },
    Reply {
        number: u32,
        text: String,
    },
    /// Somebody looks at them, or not any more. Until then none goes by itself.
    Hold(bool),
}
