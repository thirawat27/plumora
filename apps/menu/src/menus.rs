//! What this program shows: the start menu, and the panel on which somebody leaves. Of both there is one at a time.

use std::time::Instant;

use alovira::Ui;
use plumora_look::link::{State, Topic};
use plumora_look::surface::{Layer, Look};
use plumora_look::{Desktop, Popup, Program};

use crate::launcher::{Launcher, REST};
use crate::leaving::{self, Leaving};

/// How a key asks for the panel, as in `ctrl+alt+delete = ask leave`.
const LEAVE: &str = "leave";

pub struct Menus {
    launcher: Launcher,
    leaving: Leaving,
}

impl Menus {
    pub fn new() -> Self {
        Self { launcher: Launcher::new(), leaving: Leaving::default() }
    }
}

impl Program for Menus {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let mut layers = self.launcher.layers(desktop);
        layers.extend(self.leaving.layers(desktop));
        layers
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Menu, Topic::Leave, Topic::Ways]
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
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
    }

    fn ask_for_menu(&mut self, desktop: &mut Desktop) {
        if self.leaving.is_open() {
            return self.leaving.close();
        }
        self.launcher.ask_for_menu(desktop);
    }

    fn ask_for(&mut self, what: &str, desktop: &mut Desktop) {
        if what == LEAVE {
            self.hear(State::Leave(None), desktop);
        }
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if layer.name == leaving::NAME {
            return self.leaving.draw(layer, ui, desktop);
        }
        let look = self.launcher.draw(layer, ui, desktop);
        if let Some(marked) = self.launcher.wants_to_leave() {
            self.leaving.show(marked, Some(layer.screen), desktop);
        }
        look
    }

    fn rests(&self) -> Option<Instant> {
        if self.launcher.is_open() || self.leaving.is_open() {
            return None;
        }
        self.launcher.closed().max(self.leaving.closed()).map(|closed| closed + REST)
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
