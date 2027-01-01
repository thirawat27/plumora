//! Videos of the screen.

use crate::kinds::{Switch, Text};
use crate::setting::Setting;

/// Where they are kept: a folder in the one for videos, or a whole path.
pub static VIDEO_FOLDER: Setting<Text> = Setting { name: "video.folder", kind: Text("Screen recordings") };

/// Whether what the computer plays is heard in them.
pub static VIDEO_SOUND: Setting<Switch> = Setting { name: "video.sound", kind: Switch(true) };

/// Whether the microphone is heard in them.
pub static VIDEO_MICROPHONE: Setting<Switch> = Setting { name: "video.microphone", kind: Switch(false) };

/// Whether the pointer is in them.
pub static VIDEO_POINTER: Setting<Switch> = Setting { name: "video.pointer", kind: Switch(true) };
