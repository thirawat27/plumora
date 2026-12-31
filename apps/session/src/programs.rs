//! Where the programs of Plumora lie that nobody starts by hand.

use std::path::PathBuf;

const PROGRAMS: &str = "/usr/lib/plumora";

/// `PLUMORA_PROGRAMS` names another folder, to try out what has just been built.
pub fn place_of(program: &str) -> PathBuf {
    std::env::var_os("PLUMORA_PROGRAMS").map_or_else(|| PathBuf::from(PROGRAMS), PathBuf::from).join(program)
}
