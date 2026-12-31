//! What this program shows: the start menu, the panel on which somebody leaves, and the quick one. There is one at a time.

use std::time::Instant;

use alovira::Ui;
use plumora_look::link::{State, Topic};
use plumora_look::surface::{Layer, Look};
use plumora_look::{Desktop, Popup, Program};

use crate::launcher::{Launcher, REST};
use crate::leaving::{self, Leaving};
use crate::quick::{self, Quick};

/// How a key asks for the panel, as in `ctrl+alt+delete = ask leave`.
const LEAVE: &str = "leave";

pub struct Menus {
    launcher: Launcher,
    leaving: Leaving,
    quick: Quick,
}

impl Menus {
    pub fn new() -> Self {
        Self { launcher: Launcher::new(), leaving: Leaving::default(), quick: Quick::default() }
    }
}

impl Program for Menus {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let mut layers = self.launcher.layers(desktop);
        layers.extend(self.leaving.layers(desktop));
        layers.extend(self.quick.layers());
        layers
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Menu, Topic::Leave, Topic::Ways, Topic::Clips]
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        if let State::Clips(_) = &state {
            return self.quick.hear(state);
        }
        if let State::Ways(ways) = &state {
            self.launcher.know(ways);
        }
        let was_open = self.leaving.is_open();
        if !self.leaving.hear(&state, desktop) {
            self.launcher.hear(state, desktop);
        }
        if !was_open && self.leaving.is_open() {
            self.launcher.give_way(desktop);
        }
        if self.leaving.is_open() || self.launcher.is_open() {
            self.quick.close();
        }
    }

    fn ask_for_menu(&mut self, desktop: &mut Desktop) {
        if self.leaving.is_open() {
            return self.leaving.close();
        }
        self.quick.close();
        self.launcher.ask_for_menu(desktop);
    }

    fn ask_for(&mut self, what: &str, desktop: &mut Desktop) {
        if what == LEAVE {
            self.hear(State::Leave(None), desktop);
        } else if !self.leaving.is_open() && self.quick.ask(what, desktop) {
            self.launcher.give_way(desktop);
        }
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if layer.name == leaving::NAME {
            return self.leaving.draw(layer, ui, desktop);
        }
        if layer.name == quick::NAME {
            return self.quick.draw(ui, desktop);
        }
        let look = self.launcher.draw(layer, ui, desktop);
        if let Some(marked) = self.launcher.wants_to_leave() {
            self.leaving.show(marked, Some(layer.screen), desktop);
        }
        look
    }

    fn rests(&self) -> Option<Instant> {
        if self.launcher.is_open() || self.leaving.is_open() || self.quick.is_open() {
            return None;
        }
        self.launcher.closed().max(self.leaving.closed()).max(self.quick.closed()).map(|closed| closed + REST)
    }

    fn popup(&self) -> Option<Popup> {
        self.launcher.popup()
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.launcher.draw_popup(ui, desktop)
    }

    fn popup_closed(&mut self) {
        self.launcher.popup_closed();
    }
}
