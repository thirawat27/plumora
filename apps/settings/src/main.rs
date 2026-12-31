//! `plumora-settings`, the settings of the desktop and of the computer. `plumora settings <page>` opens it.

mod cleaning;
mod clock;
mod command;
mod disks;
mod edited;
mod face;
mod find;
mod fingers;
mod firewall;
mod here;
mod invite;
mod keys;
mod pages;
mod people;
mod printers;
mod rows;
mod service;
mod side;
mod small;
mod window;

use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::link::{Act, Talk, socket};

fn main() -> ExitCode {
    let page = std::env::args().nth(1).unwrap_or_default();
    if !page.is_empty() && pages::called(&page).is_none() {
        complain!("plumora-settings: there is no page {page}, only {}", pages::names());
        return ExitCode::from(2);
    }
    // One window is enough. It shows the page, and comes to the front.
    let talk = socket().ok().and_then(|place| Talk::begin(&place).ok());
    if talk.is_some_and(|mut talk| talk.act(Act::Page(page.clone())).is_ok()) {
        return ExitCode::SUCCESS;
    }
    match plumora_look::run(&mut window::Control::new(&page)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            complain!("plumora-settings: {error}");
            ExitCode::FAILURE
        }
    }
}
