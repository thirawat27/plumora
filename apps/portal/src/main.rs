//! `plumora-portal`: programs ask `xdg-desktop-portal` for pictures of the screen, and to show it to others and let them
//! use it, and that asks here. Nothing is given without a yes on the screen.

mod board;
mod bus;
mod clipboard;
mod common;
mod hands;
mod remote;
mod request;
mod screencast;
mod screenshot;
mod sessions;
#[cfg(test)]
mod trying;

use std::io::Read;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;

use plumora_base::{always, complain};

const HELP: &str = "\
plumora-portal

Answers programs that ask the portal for a picture of the screen, a color from it, to show it to others, or to let them
use the computer. The session starts it.

  --with-input   ends when its input does
  --help         shows this
  --version      shows the version";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let is_with_input = match words.as_slice() {
        [] => false,
        ["--with-input"] => true,
        ["--help"] => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        ["--version"] => {
            println!("plumora {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            complain!("{HELP}");
            return ExitCode::from(2);
        }
    };
    if is_with_input {
        thread::spawn(|| {
            // What it says does not matter, only that nobody can say anything any more.
            let _ = std::io::copy(&mut std::io::stdin().by_ref(), &mut std::io::sink());
            std::process::exit(0);
        });
    }
    // The end of the program ends it.
    let (_sender, never) = channel::<()>();
    let place: request::Place = Arc::new(plumora_link::own_session);
    always("the bus of the session", &never, || bus::live(None, Arc::clone(&place)));
    ExitCode::SUCCESS
}
