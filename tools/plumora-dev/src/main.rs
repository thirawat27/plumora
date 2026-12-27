//! Development tool of Plumora: builds its package and tests it.

mod arch;
mod linux;
mod package;
mod words;

use arch::Arch;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo plumora <command> [amd64 | arm64]

  package       builds the package for Debian
  parts <new folder>  builds what is the same on all distributions; package/make finishes it on one of them
  unit          runs the tests of the command `undora`, which needs Linux
  words         brings the files with translations up to date with the texts in the code

The last word is the architecture; without it, it is that of this computer.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(target) = std::env::var(package::LINKING) {
        return finish(package::link(&target, &arguments));
    }
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    // The words after `exec` belong to another program.
    finish(match arguments[..] {
        ["exec", program, ref rest @ ..] => linux::execute(program, rest),
        _ => arch::choose(&arguments).and_then(|(arch, words)| command(words, arch)),
    })
}

fn command(words: &[&str], arch: &'static Arch) -> Result<(), String> {
    match words {
        ["package"] => package::build(arch),
        ["parts", folder] => package::parts(arch, folder),
        ["unit"] => package::unit_tests(arch),
        ["words"] => words::update(),
        _ => Err(USAGE.to_string()),
    }
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
