//! The window: what it has open, and where everything lies in it.

use std::os::fd::BorrowedFd;
use std::path::PathBuf;

use alovira::{Rect, Ui};
use plumora_look::surface::{Brought, CarryEvent, Look, OwnWindow};
use plumora_look::words::to_say;
use plumora_look::{Answer, Ask, Buttons, Desktop, Menu, Popup, Program, follow_arrows, turn};

use crate::does::Does;
use crate::does::Which;
use crate::entry::Place;
use crate::foot;
use crate::lay::Lay;
use crate::menus::Facts;
use crate::over::Dialog;
use crate::settled;
use crate::side;
use crate::state::{Files, NAME};
use crate::top;

const TITLE: &str = to_say("Files");
/// A window that is not wider has no room for the places.
const NARROW: f32 = 520.0;

impl Files {
    /// Nothing can be done beside it.
    fn is_asked(&self) -> bool {
        self.dialog.is_some() || self.works.all.iter().any(|work| work.asks())
    }

    fn take(&mut self, desktop: &mut Desktop) {
        self.take_works(desktop);
        for told in self.drives.take() {
            self.take_drives(told, desktop);
        }
        let view = self.view;
        let panes =
            self.tabs.iter_mut().enumerate().filter(|(at, _)| *at == self.at).flat_map(|(_, tab)| &mut tab.sides);
        panes.for_each(|pane| pane.follow(view));
        if !self.about.is_empty() && !self.seen().is_new {
            let paths = std::mem::take(&mut self.about);
            self.open_about(paths, desktop);
        }
        if self.dialog.is_none() && !self.left.is_empty() {
            self.dialog = Some(Dialog::Left(self.left.remove(0)));
        }
    }

    pub fn open_menu(&mut self, ui: &mut Ui, around: Rect, which: Which, desktop: &Desktop) {
        let items = self.with_facts(desktop, |facts| facts.items(which));
        let side = plumora_look::surface::Side::Below;
        self.menu = Some(Menu::new(ui, (None, side), around, items));
        self.has_more = which == Which::More;
    }

    pub fn open_menu_at(&mut self, ui: &mut Ui, at: alovira::Vec2, room: Rect, desktop: &Desktop) {
        let items = self.with_facts(desktop, |facts| facts.items(Which::Main));
        self.has_more = false;
        self.menu = Some(Menu::at(ui, None, at, (room, desktop.words.is_from_right()), items));
    }

    fn with_facts<T>(&self, desktop: &Desktop, make: impl FnOnce(&Facts<'_>) -> T) -> T {
        let pane = self.seen();
        let taken = pane.taken();
        let is_archive = pane.only().is_some_and(|only| {
            let kind = plumora_deeds::archive_of(&only.name).filter(|_| !only.is_folder);
            kind.is_some_and(|(kind, _)| self.tools.unpacks(kind).is_some())
        });
        let commands: Vec<String> = self.commands.iter().map(|own| own.name.clone()).collect();
        make(&Facts {
            words: &desktop.words,
            view: self.view,
            count: taken.len(),
            is_folder: taken.iter().any(|entry| entry.is_folder),
            is_archive,
            is_trash: pane.place == Place::Trash,
            has_desktop: crate::on_desktop::can(pane.place.folder()),
            is_found: matches!(pane.place, Place::Found(..)),
            has_two_sides: self.other().is_some(),
            can_paste: true,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
            tools: &self.tools,
            commands: &commands,
        })
    }

    fn has_places(&self) -> bool {
        self.shows_side && self.room.width() >= NARROW
    }

    /// So far from the start of the window the files begin.
    pub fn begin(&self) -> f32 {
        if self.has_places() { side::WIDE + 6.0 } else { 8.0 }
    }

    fn draw_all(&mut self, ui: &mut Ui, whole: Lay, desktop: &mut Desktop) {
        let (left, right) = Buttons::of(&desktop.settings, &desktop.words).room();
        let taken = if whole.is_mirrored { (right, left) } else { (left, right) };
        self.bar(ui, whole.top(top::HIGH), taken, desktop);
        let mut rest = whole.below(top::HIGH);
        if self.has_places() {
            self.places(ui, rest.with(rest.part(0.0, side::WIDE)), desktop);
        }
        rest = rest.with(rest.part(self.begin(), rest.wide()));
        if self.tabs.len() > 1 {
            self.tab_row(ui, rest.top(top::TABS), desktop);
            rest = rest.below(top::TABS);
        }
        let low = foot::HIGH + self.high_of_works();
        let high = (rest.area.height() - low).max(0.0);
        self.sides(ui, rest.top(high), desktop);
        self.foot(ui, rest.below(high), desktop);
    }

    fn sides(&mut self, ui: &mut Ui, lay: Lay, desktop: &mut Desktop) {
        let count = self.tabs[self.at].sides.len();
        if count == 1 {
            let wide = self.wide_of_aside().filter(|_| self.view.has_preview);
            let files = lay.with(lay.part(0.0, lay.wide() - wide.unwrap_or(0.0)));
            self.content(ui, files, 0, desktop);
            return match wide {
                Some(wide) => self.beside_files(ui, lay.with(lay.at_end(8.0, wide - 4.0)), desktop),
                None => self.aside = None,
            };
        }
        self.aside = None;
        let half = 0.5 * lay.wide();
        for at in 0..count {
            let from = at as f32 * half;
            let side = lay.with(lay.part(from, from + half - 4.0));
            self.content(ui, side, at, desktop);
        }
    }
}

impl Program for Files {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = top::title_of(&self.seen().place, desktop);
        let title = format!("{title} – {}", desktop.words.say(TITLE));
        Some(OwnWindow { program: NAME, title, size: (960, 640), least: (420, 340) })
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        self.holds_ctrl = ui.ctx.input.modifiers.ctrl;
        self.view = settled::view(&desktop.settings);
        self.take(desktop);
        let whole = Lay::new(ui.area(), desktop.words.is_from_right());
        let is_asked = self.is_asked();
        if !is_asked && self.menu.is_none() && ui.ctx.input.focused {
            self.press(ui, desktop);
        }
        follow_arrows(ui);
        self.goals.clear();
        self.room = whole.area;
        ui.reachable(!is_asked, |ui| self.draw_all(ui, whole, desktop));
        let is_asked = self.is_asked();
        turn(ui, "dialogs", is_asked, |ui| self.dialogs(ui, whole, desktop));
    }

    fn popup(&self) -> Option<Popup> {
        self.menu.as_ref().map(Menu::popup)
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(mut menu) = self.menu.take() else { return Look::default() };
        let (look, answer) = menu.draw(ui, desktop.words.is_from_right());
        match answer {
            Answer::Closed => {}
            Answer::Chosen(Does::Menu(which)) => {
                let items = self.with_facts(desktop, |facts| facts.items(which));
                menu.fill(ui, items);
                self.menu = Some(menu);
            }
            Answer::Chosen(does) => {
                let time = ui.ctx.time();
                self.does(does, time, desktop);
            }
            Answer::Open => self.menu = Some(menu),
        }
        look
    }

    fn popup_closed(&mut self) {
        self.menu = None;
    }

    fn is_done(&self) -> bool {
        self.is_over
    }

    fn asks(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    fn carried_in_window(&mut self, event: CarryEvent, desktop: &mut Desktop) {
        self.hear_carried(event, desktop);
    }

    fn takes_files(&self) -> bool {
        true
    }

    fn brought(&mut self, brought: Brought, desktop: &mut Desktop) {
        self.take_brought(brought, desktop);
    }

    fn pasted(&mut self, files: Vec<PathBuf>, is_cut: bool, desktop: &mut Desktop) {
        self.take_pasted(files, is_cut, desktop);
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.bell.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.bell.hush()
    }
}
