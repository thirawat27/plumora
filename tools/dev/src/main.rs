//! `cargo plumora`: builds, checks and tries Plumora.

// Somebody sits in front of it.
#![allow(clippy::print_stderr)]

mod check;
mod containers;
mod distributions;
mod machine;
mod news;
mod package;
mod steps;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use distributions::Distribution;

const HELP: &str = "\
cargo plumora <command>

  check                       looks for code that breaks the rules of docs/PLAN.md
  news                        fails when Luminus or a C library that it needs has a newer version
  test [<distribution>]       runs all tests that need no machine, on debian if nothing else is said
  package <distribution>...   makes the packages, in target/plumora/<distribution>
  machine <distribution>...   makes the packages and uses each one in a virtual machine

The distributions are debian, ubuntu, fedora, arch and opensuse, or all. There is also any: an archive with an installer for
every other distribution with glibc, which `machine` uses in containers of some of them. And alpine, whose package it
uses in a container too. Everything but check and news needs Docker, and machine needs QEMU: on Windows that of WSL.";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<(), String> {
    // Only for `machine`, which starts itself again in WSL, where the folder of the project has another name.
    if let ["start-machine", folder] = words {
        return machine::start(Path::new(folder));
    }
    let root = root();
    match words {
        ["check"] => check::run(&root),
        ["news"] => news::run(&root),
        ["test"] => containers::test(&root, distributions::ALL[0]),
        ["test", name] => containers::test(&root, Distribution::called(name)?),
        ["package", names @ ..] if !names.is_empty() => {
            programs(&root, names)?;
            each(names, |distribution| package::make(&root, distribution).map(|_| ()))
        }
        ["machine", names @ ..] if !names.is_empty() => {
            programs(&root, names)?;
            each(names, |distribution| {
                let package = package::make(&root, distribution)?;
                machine::tries(&root, distribution, &package)
            })
        }
        ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            Ok(())
        }
        _ => Err(HELP.to_string()),
    }
}

/// Builds what these distributions share, once.
fn programs(root: &Path, names: &[&str]) -> Result<(), String> {
    let mut bases: Vec<Distribution> = Vec::new();
    for distribution in distributions::called(names)? {
        if !bases.contains(&distribution.base()) {
            bases.push(distribution.base());
        }
    }
    bases.into_iter().try_for_each(|base| containers::programs(root, base))
}

/// Goes on with the others when one fails, and says at the end which ones did.
fn each(names: &[&str], does: impl Fn(Distribution) -> Result<(), String>) -> Result<(), String> {
    let mut failed = Vec::new();
    for distribution in distributions::called(names)? {
        if let Err(error) = does(distribution) {
            eprintln!("{}: {error}", distribution.name);
            failed.push(distribution.name);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("failed: {}", failed.join(", "))) }
}

/// The folder of the project. Cargo says where this package lies, so it works from every folder in it.
fn root() -> PathBuf {
    // Cargo says it to what it runs. What was built in may be another copy of the project, because copies can share the
    // folder in which they are built.
    let own = env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    Path::new(&own).ancestors().nth(2).expect("tools/dev lies in the project").to_path_buf()
}
