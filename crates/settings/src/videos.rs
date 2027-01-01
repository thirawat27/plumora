//! Videos of the screen.

use crate::kinds::{Choice, Number, Switch, Text};
use crate::setting::Setting;

/// Where they are kept: a folder in the one for videos, or a whole path.
pub static VIDEO_FOLDER: Setting<Text> = Setting { name: "video.folder", kind: Text("Screen recordings") };

/// Whether what the computer plays is heard in them.
pub static VIDEO_SOUND: Setting<Switch> = Setting { name: "video.sound", kind: Switch(true) };

/// Whether the microphone is heard in them.
pub static VIDEO_MICROPHONE: Setting<Switch> = Setting { name: "video.microphone", kind: Switch(false) };

/// Whether the pointer is in them.
pub static VIDEO_POINTER: Setting<Switch> = Setting { name: "video.pointer", kind: Switch(true) };

/// How many pictures they have in a second.
pub static VIDEO_RATE: Setting<Number> =
    Setting { name: "video.rate", kind: Number { usual: 60, least: 5, most: 120 } };

/// The more, the sharper the pictures, and the larger the files.
pub static VIDEO_QUALITY: Setting<Number> =
    Setting { name: "video.quality", kind: Number { usual: 100, least: 1, most: 100 } };

/// How large the pictures are, in percent of what is on the screen.
pub static VIDEO_SIZE: Setting<Number> =
    Setting { name: "video.size", kind: Number { usual: 100, least: 10, most: 100 } };

/// Settings that go well together: the rate, the quality and the size.
pub const VIDEO_STYLES: [[i64; 3]; 3] = [[60, 100, 100], [60, 60, 100], [20, 35, 70]];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Files {
    /// What this computer can do, and most others can play.
    #[default]
    Any,
    Mp4,
    Webm,
}

/// The kind of the files.
pub static VIDEO_FILES: Setting<Choice<Files>> =
    Setting { name: "video.files", kind: Choice(&[("any", Files::Any), ("mp4", Files::Mp4), ("webm", Files::Webm)]) };

/// So many seconds are left to get ready.
pub static VIDEO_AFTER: Setting<Number> =
    Setting { name: "video.after", kind: Number { usual: 0, least: 0, most: 60 } };
