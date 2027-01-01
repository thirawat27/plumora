//! Switching from one kind of work to another, with the sets of programs that are kept in the settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkAct {
    /// Shows all of them, so that somebody can choose.
    Choose,
    /// Closes the windows that do not belong to the one with this name, and begins with it.
    Switch(String),
    /// Keeps how everything is now under this name.
    Save(String),
}
