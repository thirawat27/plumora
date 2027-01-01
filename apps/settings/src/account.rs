//! An account for calendars that is not there yet.

/// What somebody types for a new account.
#[derive(Default)]
pub struct New {
    /// Somebody says where the server is.
    pub has_address: bool,
    pub address: String,
    pub name: String,
    pub password: String,
}
