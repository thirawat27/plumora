//! `plumora-settings`, the settings of the desktop and of the computer. `plumora settings <page>` opens it.

mod account;
mod alarm;
mod cleaning;
mod clock;
mod command;
mod disks;
mod edited;
mod face;
mod find;
mod fingers;
mod firewall;
mod hands;
mod here;
mod invite;
mod keeper;
mod keys;
mod looks;
mod moving;
mod pages;
mod pens;
mod people;
mod phones;
mod plain_clock;
mod printers;
mod rights;
mod rows;
mod scan;
mod service;
mod shares;
mod side;
mod small;
mod thunder;
mod tint;
mod tokens;
mod under;
mod welcome;
mod window;

use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::Program;
use plumora_look::link::{Act, Talk, socket};

/// Not a page, but the questions for somebody who is here for the first time.
const WELCOME: &str = "--welcome";

fn main() -> ExitCode {
    let page = std::env::args().nth(1).unwrap_or_default();
    if page == WELCOME {
        return shown(&mut welcome::Welcome::new());
    }
    if !page.is_empty() && pages::called(&page).is_none() {
        complain!("plumora-settings: there is no page {page}, only {}", pages::names());
        return ExitCode::from(2);
    }
    // One window is enough. It shows the page, and comes to the front.
    let talk = socket().ok().and_then(|place| Talk::begin(&place).ok());
    if talk.is_some_and(|mut talk| talk.act(Act::Page(page.clone())).is_ok()) {
        return ExitCode::SUCCESS;
    }
    shown(&mut window::Control::new(&page))
}

fn shown(program: &mut impl Program) -> ExitCode {
    match plumora_look::run(program) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-settings: {error}");
            ExitCode::FAILURE
        }
    }
}
