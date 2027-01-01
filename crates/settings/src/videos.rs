//! Videos of the screen.

use crate::kinds::{Choice, Switch, Text};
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
pub static VIDEO_RATE: Setting<Choice<u32>> =
    Setting { name: "video.rate", kind: Choice(&[("30", 30), ("60", 60), ("24", 24), ("15", 15)]) };

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    #[default]
    Usual,
    Best,
    Small,
}

/// Whether the pictures are as good as they can be, or the files small.
pub static VIDEO_QUALITY: Setting<Choice<Quality>> = Setting {
    name: "video.quality",
    kind: Choice(&[("usual", Quality::Usual), ("best", Quality::Best), ("small", Quality::Small)]),
};

/// How high the pictures are at most, in pixels. Nothing is as large as it is on the screen.
pub static VIDEO_SIZE: Setting<Choice<Option<u32>>> = Setting {
    name: "video.size",
    kind: Choice(&[("whole", None), ("1440", Some(1440)), ("1080", Some(1080)), ("720", Some(720))]),
};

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
pub static VIDEO_AFTER: Setting<Choice<u32>> =
    Setting { name: "video.after", kind: Choice(&[("0", 0), ("3", 3), ("5", 5), ("10", 10)]) };
