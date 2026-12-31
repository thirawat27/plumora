//! What polkit wants to know from somebody.

use plumora_bus::Later;

use crate::users::User;

/// What somebody is asked.
#[derive(Clone)]
pub struct Request {
    pub cookie: String,
    /// What it is for, in the language of the desktop.
    pub message: String,
    /// The rule that asks, such as `org.freedesktop.timedate1.set-timezone`.
    pub action: String,
    /// The program that wants it, as far as that can be known.
    pub program: Option<String>,
    /// One of them has to say who they are. There is always one.
    pub users: Vec<User>,
    /// Whether polkit has its answer. Without it nothing is allowed.
    pub done: Later<bool>,
}
