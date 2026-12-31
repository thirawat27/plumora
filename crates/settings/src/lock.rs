//! The settings of the locked screens, and of what happens when nobody is there.

use crate::kinds::{Choice, Number, Switch};
use crate::setting::Setting;

/// After how many minutes without anybody the screens are locked. 0 is never.
pub static LOCK_AFTER: Setting<Number> =
    Setting { name: "lock.after", kind: Number { usual: 10, least: 0, most: 120 } };

/// How many seconds after that a key is enough, without the password.
pub static LOCK_GRACE: Setting<Number> = Setting { name: "lock.grace", kind: Number { usual: 0, least: 0, most: 120 } };

/// Whether they are locked before the computer sleeps.
pub static LOCK_SLEEP: Setting<Switch> = Setting { name: "lock.sleep", kind: Switch(true) };

/// What everybody can read of the messages that have come since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockNotices {
    /// How many there are.
    Number,
    Nothing,
    /// Who has sent them, and what stands in them.
    All,
}

pub static LOCK_NOTICES: Setting<Choice<LockNotices>> = Setting {
    name: "lock.notices",
    kind: Choice(&[("number", LockNotices::Number), ("nothing", LockNotices::Nothing), ("all", LockNotices::All)]),
};

/// After how many minutes without anybody the screens go off. 0 is never.
pub static SCREENS_OFF: Setting<Number> =
    Setting { name: "power.screens_off", kind: Number { usual: 15, least: 0, most: 120 } };
