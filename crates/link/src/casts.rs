//! Showing a screen or a window to others, letting them use the computer, and making a video of it. The session takes the
//! wish, as with a picture, and the program that it starts talks with whoever asked until it is over.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct CastWanted {
    /// The program that wants it. Nothing if it is for the person, as a video.
    pub who: Option<String>,
    /// What may be shown. Nothing of both is only for using the computer.
    pub screens: bool,
    pub windows: bool,
    /// More than one at a time.
    pub many: bool,
    /// The pointer is part of the picture.
    pub pointer: bool,
    /// What it wants to use.
    pub uses: Uses,
    /// Somebody can allow it for the next time, too.
    pub can_remember: bool,
    /// What somebody has allowed for this time. If it is not there any more, somebody is asked again.
    pub remembered: Option<Remembered>,
    pub video: Option<VideoWanted>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Uses {
    pub keys: bool,
    pub pointer: bool,
    /// What is copied, in both ways.
    pub clipboard: bool,
}

impl Uses {
    /// Whether somebody could do something with it.
    pub const fn any(self) -> bool {
        self.keys || self.pointer
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Remembered {
    pub all: Vec<CastSource>,
    pub uses: Uses,
}

/// What is shown, so that it is known again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CastSource {
    /// By its connector.
    Screen(String),
    Window {
        program: String,
        title: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct VideoWanted {
    pub what: VideoWhat,
    /// This file, which must not be there yet. Otherwise it goes to the usual folder.
    pub file: Option<PathBuf>,
    /// What the computer plays, and what its microphone hears, or as the settings say it.
    pub sound: Option<bool>,
    pub microphone: Option<bool>,
    /// Settings that are others for this one, by their names and as somebody types them.
    pub more: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VideoWhat {
    /// Somebody chooses it.
    #[default]
    Choose,
    /// The screen that is used, at once.
    Screen,
    /// The window that is used, at once.
    Window,
    /// A part of the screen with this connector: from the left and the top, and how large, in its pixels.
    Part(String, [u32; 4]),
}

/// To whoever asked, one after the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CastTold {
    Began(Began),
    /// A stream has another size now.
    Size {
        number: u32,
        size: (u32, u32),
    },
    /// The last one: a video is done, and lies here.
    Saved(PathBuf),
    /// The last one: nobody allowed it, or somebody has ended it.
    Left,
    /// The last one.
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Began {
    pub streams: Vec<Stream>,
    pub uses: Uses,
    /// For the next time, if somebody allowed it for that.
    pub remembers: Option<Remembered>,
    /// What each key writes, in the words of XKB, if they can be used.
    #[serde(default)]
    pub keys: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stream {
    /// Under which PipeWire has it.
    pub number: u32,
    pub size: (u32, u32),
    /// Where the screen lies among the others, in points, if it is one.
    pub place: Option<(i32, i32)>,
}

/// From whoever asked: what the person far away does. Places are in points of the stream with this number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CastDoes {
    Move(f64, f64),
    MoveTo {
        stream: u32,
        x: f64,
        y: f64,
    },
    /// By the number of the kernel.
    Button {
        button: u32,
        is_down: bool,
    },
    Scroll {
        x: f64,
        y: f64,
        is_over: bool,
    },
    /// Steps of a wheel.
    Turn {
        is_across: bool,
        steps: i32,
    },
    /// By the number of the kernel.
    Key {
        key: u32,
        is_down: bool,
    },
    /// By what it writes, in the numbers of X11.
    Sign {
        sign: u32,
        is_down: bool,
    },
}

/// One that goes on now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cast {
    /// Of the process that does it.
    pub number: u32,
    pub kind: CastKind,
    /// The program that gets it. Empty when nobody knows it, or when it is a video.
    pub who: String,
    /// The names of the windows and screens.
    pub what: Vec<String>,
    /// In seconds since 1970.
    pub since: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CastKind {
    /// Somebody else sees it.
    Shows,
    /// Somebody else uses the computer.
    Uses,
    Video,
}

/// With the one that has this number, or with all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastAct {
    pub number: Option<u32>,
    pub does: CastWish,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CastWish {
    End,
    /// Somebody chooses something else to show.
    Change,
}
