//! The settings of the pictures of the screen.

use crate::kinds::{Switch, Text};
use crate::setting::Setting;

/// Where they are kept: a folder in the one for pictures, or a whole path. The usual one is called as the language says it.
pub static SHOT_FOLDER: Setting<Text> = Setting { name: "shot.folder", kind: Text("Screenshots") };

/// Whether the pointer is in them.
pub static SHOT_POINTER: Setting<Switch> = Setting { name: "shot.pointer", kind: Switch(false) };

/// Whether one that is saved can also be pasted.
pub static SHOT_COPY: Setting<Switch> = Setting { name: "shot.copy", kind: Switch(true) };
