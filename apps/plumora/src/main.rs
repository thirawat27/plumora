//! `plumora`, for the terminal, for scripts and for keys.

mod events;
mod failure;
mod setting;
mod trace;

use std::io::{self, Write};
use std::process::ExitCode;

use failure::Failure;

const HELP: &str = "\
plumora <command>

  setting                  shows all settings
  setting <name>           shows this one
  setting <name> <value>   changes it, and the desktop follows at once. `usual` sets it back
  check                    looks for mistakes in the file with the settings
  events                   says what changes, as long as it runs
  trace [seconds]          looks whether the desktop draws in time, and what takes the longest

  --json      in front of a command: shows it for a program. `events` always does
  --help      shows this
  --version   shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (code, why) = match run(&words) {
        Ok(()) | Err(Failure::Unheard) => return ExitCode::SUCCESS,
        Err(Failure::Failed(why)) => (1, why),
        Err(Failure::Asked(why)) => (2, why),
    };
    eprintln!("plumora: {why}");
    ExitCode::from(code)
}

fn run(words: &[&str]) -> Result<(), Failure> {
    let (json, words) = match words {
        ["--json", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let mut out = io::stdout().lock();
    match words {
        [] | ["--help" | "-h" | "help"] => writeln!(out, "{HELP}")?,
        ["--version"] => writeln!(out, "plumora {}", env!("CARGO_PKG_VERSION"))?,
        ["setting"] => setting::all(&mut out, json)?,
        ["setting", name] => setting::one(&mut out, name, json)?,
        ["setting", name, value] => setting::change(name, value)?,
        ["check"] => setting::check(&mut out)?,
        ["events"] => events::show(&mut out)?,
        ["trace"] => trace::show(&mut out, trace::USUAL, json)?,
        ["trace", seconds] => trace::show(&mut out, seconds, json)?,
        [word, ..] => {
            return Err(Failure::Asked(format!("cannot do `{word}` like that: `plumora --help` shows what it can do")));
        }
    }
    Ok(())
}
