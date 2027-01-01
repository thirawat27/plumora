//! What this program shows: the start menu, the panel on which somebody leaves, the quick one, and what belongs to the
//! windows. There is one at a time.

use std::time::Instant;

use alovira::Ui;
use plumora_look::link::{Act, NoticeAct, State, Topic};
use plumora_look::surface::{Layer, Look, MenuWanted};
use plumora_look::{Desktop, Mender, Popup, Program};

use crate::launcher::{Launcher, rest};
use crate::leaving::{self, Leaving};
use crate::quick::{self, Quick};
use crate::shots;
use crate::windows::menu::{self as window_menu, WindowMenu};
use crate::windows::overview::{self, Overview};
use crate::windows::switcher;

/// How a key asks for the panel, as in `ctrl+alt+delete = ask leave`.
const LEAVE: &str = "leave";

pub struct Menus {
    launcher: Launcher,
    leaving: Leaving,
    quick: Quick,
    window_menu: WindowMenu,
    overview: Overview,
    mender: Mender,
}

impl Menus {
    fn mend(&mut self, desktop: &mut Desktop) {
        let Err(why) = self.mender.mend(desktop) else { return };
        let title = desktop.words.say("The text stays as it is").to_string();
        let (text, icon) = (desktop.words.say(why).to_string(), "input-keyboard".into());
        desktop.act(Act::Notice(NoticeAct::Show { title, text, icon, is_urgent: false, file: None }));
    }

    pub fn new() -> Self {
        Self {
            mender: Mender::default(),
            launcher: Launcher::new(),
            leaving: Leaving::default(),
            quick: Quick::default(),
            window_menu: WindowMenu::default(),
            overview: Overview::default(),
        }
    }

    /// Another one comes.
    fn close_small(&mut self) {
        self.quick.close();
        self.window_menu.close();
        self.overview.close();
    }
}

impl Program for Menus {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let mut layers = self.launcher.layers(desktop);
        layers.extend(self.leaving.layers(desktop));
        layers.extend(self.quick.layers());
        layers.extend(self.overview.layers(desktop));
        layers.extend(self.window_menu.layers());
        layers.extend(switcher::layers(desktop));
        layers
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Menu, Topic::Leave, Topic::Ways, Topic::Timers, Topic::Clips]
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        if let State::Clips(_) = &state {
            return self.quick.hear(state);
        }
        self.launcher.know(&state);
        let was_open = self.leaving.is_open();
        if !self.leaving.hear(&state, desktop) {
            self.launcher.hear(state, desktop);
        }
        if !was_open && self.leaving.is_open() {
            self.launcher.give_way(desktop);
        }
        if self.leaving.is_open() || self.launcher.is_open() {
            self.close_small();
        }
    }

    fn ask_for_menu(&mut self, desktop: &mut Desktop) {
        if self.leaving.is_open() {
            return self.leaving.close();
        }
        self.close_small();
        self.launcher.ask_for_menu(desktop);
    }

    fn ask_for(&mut self, what: &str, desktop: &mut Desktop) {
        if shots::ask(what) {
            // What is open belongs in the picture.
        } else if what == "mend" {
            self.mend(desktop);
        } else if what == LEAVE {
            self.hear(State::Leave(None), desktop);
        } else if self.leaving.is_open() {
            // Nothing comes over it.
        } else if self.overview.ask(what, desktop) {
            if self.overview.is_open() {
                self.quick.close();
                self.window_menu.close();
                self.launcher.give_way(desktop);
            }
        } else if self.quick.ask(what, desktop) {
            self.window_menu.close();
            self.overview.close();
            self.launcher.give_way(desktop);
        }
    }

    fn ask_for_window_menu(&mut self, wanted: MenuWanted, desktop: &mut Desktop) {
        if self.leaving.is_open() {
            return;
        }
        self.window_menu.ask(wanted);
        if self.window_menu.is_open() {
            self.quick.close();
            self.overview.close();
            self.launcher.give_way(desktop);
        }
    }

    fn shows_windows(&self, desktop: &Desktop) -> bool {
        self.overview.is_open() || desktop.choosing.is_some()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if layer.name == leaving::NAME {
            return self.leaving.draw(layer, ui, desktop);
        }
        if layer.name == quick::NAME {
            return self.quick.draw(ui, desktop);
        }
        if layer.name == window_menu::NAME {
            return self.window_menu.draw(ui, desktop);
        }
        if layer.name == overview::NAME {
            return self.overview.draw(layer, ui, desktop);
        }
        if layer.name == switcher::NAME {
            return switcher::draw(ui, desktop);
        }
        let look = self.launcher.draw(layer, ui, desktop);
        if let Some(marked) = self.launcher.wants_to_leave() {
            self.leaving.show(marked, Some(layer.screen), desktop);
        }
        look
    }

    fn rests(&self, desktop: &Desktop) -> Option<Instant> {
        let own = [
            (self.launcher.is_open(), self.launcher.closed()),
            (self.leaving.is_open(), self.leaving.closed()),
            (self.quick.is_open(), self.quick.closed()),
            (self.window_menu.is_open(), self.window_menu.closed()),
            (self.overview.is_open(), self.overview.closed()),
        ];
        if own.iter().any(|(is_open, _)| *is_open) {
            return None;
        }
        own.iter().filter_map(|(_, closed)| *closed).max().map(|closed| closed + rest(desktop))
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
