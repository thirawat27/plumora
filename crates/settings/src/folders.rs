//! How the program for files shows a folder.

use crate::kinds::{Choice, Switch};
use crate::setting::Setting;

/// As a list with sizes and times, or as pictures.
pub static FILES_LIST: Setting<Switch> = Setting { name: "files.list", kind: Switch(false) };

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileOrder {
    #[default]
    Name,
    /// The last one first.
    Time,
    /// The largest first.
    Size,
    Kind,
}

pub static FILES_ORDER: Setting<Choice<FileOrder>> = Setting {
    name: "files.order",
    kind: Choice(&[
        ("name", FileOrder::Name),
        ("time", FileOrder::Time),
        ("size", FileOrder::Size),
        ("kind", FileOrder::Kind),
    ]),
};

/// The other way round.
pub static FILES_TURNED: Setting<Switch> = Setting { name: "files.turned", kind: Switch(false) };

/// Whether files are shown whose names begin with a dot.
pub static FILES_HIDDEN: Setting<Switch> = Setting { name: "files.hidden", kind: Switch(false) };

/// Whether what is chosen is shown beside the files.
pub static FILES_PREVIEW: Setting<Switch> = Setting { name: "files.preview", kind: Switch(false) };
