//! What this program shows: the start menu, the panel on which somebody leaves, the quick one, and what belongs to the
//! windows. There is one at a time.

use std::time::Instant;

use alovira::Ui;
use plumora_look::link::{Act, NoticeAct, State, Topic, WorkAct};
use plumora_look::surface::{Layer, Look, MenuWanted};
use plumora_look::{Desktop, Mender, Popup, Program, rise};

use crate::entries::Goes;
use crate::gone::{Closed, Gone};
use crate::launcher::{Launcher, rest};
use crate::leaving::{self, Leaving};
use crate::quick::{self, Quick};
use crate::shots;
use crate::windows::menu::{self as window_menu, WindowMenu};
use crate::windows::overview::{self, Overview};
use crate::windows::switcher;
use crate::work::{self, Works};

/// How a key asks for the panel, as in `ctrl+alt+delete = ask leave`.
const LEAVE: &str = "leave";
/// The same for the window that was closed last.
const REOPEN: &str = "reopen";

pub struct Menus {
    launcher: Launcher,
    leaving: Leaving,
    works: Works,
    quick: Quick,
    window_menu: WindowMenu,
    overview: Overview,
    closed: Closed,
    mender: Mender,
}

impl Menus {
    fn mend(&mut self, desktop: &mut Desktop) {
        let Err(why) = self.mender.mend(desktop) else { return };
        let title = desktop.words.say("The text stays as it is").to_string();
        let (text, icon) = (desktop.words.say(why).to_string(), "language".into());
        desktop.act(Act::Notice(NoticeAct::Show { title, text, icon, is_urgent: false, file: None }));
    }

    pub fn new() -> Self {
        Self {
            mender: Mender::default(),
            launcher: Launcher::new(),
            leaving: Leaving::default(),
            works: Works::default(),
            quick: Quick::default(),
            window_menu: WindowMenu::default(),
            overview: Overview::default(),
            closed: Closed::of_session(),
        }
    }

    /// Another one comes.
    fn close_small(&mut self) {
        self.quick.close();
        self.window_menu.close();
        self.overview.close();
    }

    /// This one, or the last one.
    fn reopen(&mut self, gone: Option<&Gone>, desktop: &mut Desktop) {
        match gone {
            Some(gone) => self.closed.open(gone, desktop),
            None => self.closed.open_last(desktop),
        }
        self.launcher.know_closed(self.closed.all());
    }

    fn work(&mut self, does: WorkAct, desktop: &mut Desktop) {
        // Nothing comes over the panel on which somebody leaves.
        if !self.leaving.is_open() {
            self.works.act(does, desktop);
        }
        if self.works.is_open() {
            self.launcher.give_way(desktop);
            self.close_small();
        }
    }
}

impl Program for Menus {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let mut layers = self.launcher.layers(desktop);
        layers.extend(self.leaving.layers(desktop));
        layers.extend(self.works.layers(desktop));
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
        &[
            Topic::Menu,
            Topic::Leave,
            Topic::Ways,
            Topic::Work,
            Topic::Reopen,
            Topic::Overview,
            Topic::Timers,
            Topic::Clips,
            // For what somebody can turn on and off with a sentence.
            Topic::Network,
            Topic::Bluetooth,
            Topic::Airplane,
            Topic::Sound,
            Topic::NoticeStand,
        ]
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        if let State::Clips(_) = &state {
            return self.quick.hear(state);
        }
        if let State::Work(does) = state {
            return self.work(does, desktop);
        }
        if let State::Reopen = state {
            return self.reopen(None, desktop);
        }
        if let State::Overview = state {
            return self.ask_for("overview", desktop);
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
            self.works.close();
            self.close_small();
        }
    }

    fn see_windows(&mut self, desktop: &mut Desktop) {
        self.works.see_windows(desktop);
        self.closed.see(desktop);
        self.launcher.know_closed(self.closed.all());
    }

    fn ask_for_menu(&mut self, desktop: &mut Desktop) {
        if self.leaving.is_open() {
            return self.leaving.close();
        }
        self.works.close();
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
        } else if what == REOPEN {
            self.reopen(None, desktop);
        } else if let Some(does) = work::asked(what) {
            let is_open = self.works.is_open() && does == WorkAct::Choose;
            if is_open { self.works.close() } else { self.work(does, desktop) }
        } else if self.works.is_open() {
            // Nor over this one.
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
        if self.leaving.is_open() || self.works.is_open() {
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
        if layer.name == work::NAME {
            return self.works.draw(layer, ui, desktop);
        }
        if layer.name == quick::NAME {
            return rise(ui, |ui| self.quick.draw(ui, desktop));
        }
        if layer.name == window_menu::NAME {
            return rise(ui, |ui| self.window_menu.draw(ui, desktop));
        }
        if layer.name == overview::NAME {
            let look = self.overview.draw(layer, ui, self.closed.all().first(), desktop);
            match self.overview.goes() {
                Some(Goes::Work(does)) => self.work(does, desktop),
                Some(Goes::Reopen(gone)) => self.reopen(Some(&gone), desktop),
                _ => {}
            }
            return look;
        }
        if layer.name == switcher::NAME {
            return switcher::draw(ui, layer.screen, desktop);
        }
        let look = rise(ui, |ui| self.launcher.draw(layer, ui, desktop));
        match self.launcher.goes() {
            Some(Goes::Leave(marked)) => self.leaving.show(marked, Some(layer.screen), desktop),
            Some(Goes::Work(does)) => self.work(does, desktop),
            Some(Goes::Reopen(gone)) => self.reopen(Some(&gone), desktop),
            None => {}
        }
        look
    }

    fn rests(&self, desktop: &Desktop) -> Option<Instant> {
        let own = [
            (self.launcher.is_open(), self.launcher.closed()),
            (self.leaving.is_open(), self.leaving.closed()),
            (self.works.is_busy(), self.works.closed()),
            (self.quick.is_open(), self.quick.closed()),
            (self.window_menu.is_open(), self.window_menu.closed()),
            (self.overview.is_open(), self.overview.closed()),
            (self.closed.is_busy(), self.closed.done()),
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
