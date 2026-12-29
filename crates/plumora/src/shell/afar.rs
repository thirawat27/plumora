//! What the settings say about using this computer from another one, and that somebody does it now.

use super::*;
use crate::afar::{self, Door};

/// What the desktop knows of it.
#[derive(Default)]
pub struct Afar {
    /// How many are there now.
    pub(super) guests: usize,
    /// Whether the program for it is there, and whether the person wants it.
    pub(super) is_there: bool,
    pub(super) is_on: bool,
    pub(super) door: Option<Door>,
}

impl Shell {
    /// At the start of the desktop, also of one that has started anew.
    pub fn start_afar(&mut self) {
        if afar::is_wanted() && afar::is_installed() {
            self.afar.is_on = true;
            self.open_door(false);
        }
    }

    pub fn set_guests(&mut self, count: usize) {
        self.afar.guests = count;
    }

    pub(super) fn read_afar(&mut self) {
        (self.afar.is_there, self.afar.is_on) = (afar::is_installed(), afar::is_wanted());
        self.afar.door = afar::door().filter(|_| self.afar.is_on);
    }

    pub(super) fn turn_afar(&mut self) {
        let on = !self.afar.is_on;
        afar::want(on);
        self.afar.is_on = on;
        if on {
            return self.open_door(false);
        }
        self.afar.door = None;
        self.worker.change("afar", afar::stop, |_, ()| {});
    }

    /// With a new password everybody who is there has to go.
    pub(super) fn open_door(&mut self, is_new: bool) {
        let teller = self.worker.teller();
        let work = move || afar::begin(is_new, &teller).map(|()| afar::door());
        self.worker.change("afar", work, |shell, done| match done {
            Ok(door) => shell.afar.door = door.filter(|_| shell.afar.is_on),
            Err(error) => {
                eprintln!("nobody can use this computer from another one: {error}");
                afar::want(false);
                (shell.afar.is_on, shell.afar.door) = (false, None);
            }
        });
    }
}
