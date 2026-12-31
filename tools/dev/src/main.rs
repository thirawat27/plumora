//! `cargo plumora`: builds, checks and tries Plumora.

mod check;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
cargo plumora <command>

  check                 look for code that breaks the rules of docs/PLAN.md";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["check"] => check::run(&root()),
        ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.to_string()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// The folder of the project. Cargo says where this package lies, so it works from every folder in it.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("tools/dev lies in the project").to_path_buf()
}
