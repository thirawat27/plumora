//! Pictures of the screen, colors from it, and what somebody draws on it. The session takes the wish, because the window manager gives them only to
//! the programs that the session starts.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::casts::VideoWhat;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ShotWanted {
    pub what: ShotWhat,
    pub to: ShotTo,
    /// So many seconds later.
    pub after: u32,
    /// With the pointer, or without it, or as the settings say it.
    pub pointer: Option<bool>,
    /// The program that wants it. Somebody has to allow it then.
    pub who: Option<String>,
}

impl ShotWanted {
    /// Whether nobody chooses anything for it.
    pub fn is_quiet(&self) -> bool {
        matches!(self.what, ShotWhat::Screen | ShotWhat::Window)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotWhat {
    /// Somebody chooses it, and can draw on it.
    #[default]
    Choose,
    /// The same, but with the windows first.
    ChooseWindow,
    /// The screen that is used, at once.
    Screen,
    /// The window that is used, at once.
    Window,
    /// The color of a point, and no picture.
    Color,
    /// Somebody draws on the screen itself, and everything below goes on. It gives no picture. The same again ends it.
    Draw,
}

/// Where it goes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotTo {
    /// As the settings say it.
    #[default]
    Usual,
    Copy,
    /// This file, which must not be there yet.
    File(PathBuf),
    /// Only to the program that asks for it.
    Asker,
}

impl Default for ShotWanted {
    fn default() -> Self {
        Self { what: ShotWhat::Choose, to: ShotTo::Usual, after: 0, pointer: None, who: None }
    }
}

/// What has come of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotDone {
    Saved(PathBuf),
    /// It is only on the clipboard.
    Copied,
    /// Red, green and blue.
    Color([u8; 3]),
    /// Somebody would rather have a video of this, and the session makes it.
    Film(VideoWhat),
    /// Nobody wanted it any more, or somebody did not allow it.
    Left,
}
