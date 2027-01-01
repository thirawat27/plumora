//! An account for calendars that is not there yet.

/// What somebody types for a new account.
#[derive(Default)]
pub struct New {
    pub kind: usize,
    pub address: String,
    pub name: String,
    pub password: String,
}
