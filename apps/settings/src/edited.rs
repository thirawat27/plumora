//! What somebody types to change a program of the start menu.

use plumora_look::programs::{Edit, Program};

/// The program that somebody changes now, and what is typed for it.
pub struct Edited {
    pub id: String,
    pub to: Edit,
    pub is_refused: bool,
}

/// How programs were, by their ids.
pub type Before = Vec<(String, Edit)>;

/// What this part of the page keeps.
#[derive(Default)]
pub struct Entries {
    pub wanted: String,
    pub edited: Option<Edited>,
    /// Those that are not as they were installed, with how they were. They are read again when the programs are.
    pub changed: Option<(Vec<Program>, Before)>,
}
