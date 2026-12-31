//! What a program says when something went wrong.

use std::fmt::Arguments;
use std::io::{Write, stderr};

/// What the macro of this name does.
pub fn complain(words: Arguments) {
    // In one piece, or the lines of two programs would mix.
    let _ = stderr().write_all(format!("{words}\n").as_bytes());
}
