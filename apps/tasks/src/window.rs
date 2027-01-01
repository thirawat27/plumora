//! The window: how busy the computer is, and below that one of its pages.

use alovira::{TextStyle, Ui, Weight};
use plumora_look::link::{State, Topic};
use plumora_look::surface::{self, OwnWindow};
use plumora_look::words::to_say;
use plumora_look::{Ask, Buttons, Desktop, Popup, Program, follow_arrows, layout, turn};

use crate::columns::{Column, USUAL, fitting};
use crate::gauges;
use crate::lay::Lay;
use crate::list::{self, Did, Head};
use crate::rows::Row;
use crate::state::{COMPUTER, PROCESSES, SENSORS, SUMS, Tasks};
use crate::{computer, sensors};

/// The name of its .desktop file.
pub const NAME: &str = "plumora-tasks";
const TITLE: &str = to_say("Task manager");
const AROUND: f32 = 20.0;
const TOP: f32 = 64.0;
const GAP: f32 = 12.0;
const FOOT: f32 = 58.0;
/// The line below what was added up.
const NOTE: f32 = 40.0;

impl Program for Tasks {
    fn topics(&self) -> &[Topic] {
        &[Topic::Spent]
    }

    fn hear(&mut self, state: State, _: &mut Desktop) {
        if let State::Spent(spent) = state {
            self.spent = Some(spent);
        }
    }

    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(TITLE).to_string();
        Some(OwnWindow { program: NAME, title, size: (860, 620), least: (620, 400) })
    }

    fn popup(&self) -> Option<Popup> {
        self.places.popup().or_else(|| self.menu.as_ref().map(|open| open.menu.popup()))
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> surface::Look {
        if self.places.popup().is_some() {
            return self.places.draw(ui, self.look.as_ref().map(|(_, look)| &**look), &desktop.words);
        }
        self.draw_menu(ui, desktop)
    }

    fn popup_closed(&mut self) {
        self.places.close();
        self.menu = None;
    }

    fn asks(&mut self) -> Option<Ask> {
        self.ask.take()
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        let by = self.press(ui, desktop);
        follow_arrows(ui);
        self.follow(ui, desktop);
        let is_covered = self.about.is_some();
        ui.reachable(!is_covered, |ui| self.content(ui, by, desktop));
        if is_covered {
            self.over(ui, desktop);
        }
    }
}

impl Tasks {
    /// `by` is how far the keys want to move a page that is no list.
    fn content(&mut self, ui: &mut Ui, by: f32, desktop: &mut Desktop) {
        let area = ui.area();
        let is_mirrored = desktop.words.is_from_right();
        let whole = Lay::new(area, is_mirrored).without(AROUND);
        let title = desktop.words.say(TITLE);
        let (left, right) = Buttons::of(&desktop.settings, &desktop.words).room();
        let (before, after) = if is_mirrored { (right, left) } else { (left, right) };
        // The buttons of the window are counted from its edge.
        let begin = (before + GAP - AROUND).max(0.0);
        let end = whole.wide() - (after + GAP - AROUND).max(0.0);
        let head = whole.line(18.0, 30.0).part(begin, end);
        let title = layout(ui, title, &TextStyle::new(21.0).weight(Weight::Bold).max_lines(1), Some(head.wide()));
        let ink = ui.surface.text();
        let at = head.text(title.size);
        ui.painter().text(at, &title, ink);
        self.pace(ui, head.part(title.size.x + GAP, head.wide()), desktop);
        let mut top = TOP;
        self.gauges.show(ui, whole.line(top, gauges::HIGH).area, desktop);
        top += gauges::HIGH + GAP;
        top += self.bar(ui, whole.line(top, 0.0), desktop) + 6.0;
        if matches!(self.tab, COMPUTER | SENSORS) {
            let name = ui.name(("page", self.tab));
            let page = whole.line(top + 6.0, (area.height() - top - 6.0).max(0.0));
            let look = self.look.as_ref().map(|(_, look)| look);
            turn(ui, "tab", self.tab, |ui| {
                ui.at(name, page.area, |ui| match look {
                    Some(look) if self.tab == COMPUTER => {
                        computer::draw(ui, look, (&self.gauges, &self.before), by, desktop);
                    }
                    _ => sensors::show(ui, look.and_then(|look| look.sensed.as_ref()), by, desktop),
                })
            });
            return;
        }
        let low = if self.tab == SUMS { NOTE } else { FOOT };
        let middle = whole.line(top, (area.height() - top - low).max(0.0));
        let rows = self.rows(desktop);
        self.list(ui, middle, &rows, desktop);
        let foot = whole.line(area.height() - low, low).area;
        if self.tab == SUMS {
            self.note(ui, foot, desktop);
        } else {
            self.foot(ui, &rows, foot, desktop);
        }
    }

    fn list(&mut self, ui: &mut Ui, place: Lay, rows: &[Row], desktop: &Desktop) {
        let columns = if self.tab == PROCESSES {
            fitting(place.wide(), self.kept.columns.as_deref())
        } else {
            let usual = fitting(place.wide(), None);
            usual.into_iter().filter(|(column, _)| USUAL.contains(column)).collect()
        };
        self.shown = match &self.kept.columns {
            Some(chosen) if self.tab == PROCESSES => chosen.clone(),
            _ => columns.iter().map(|(column, _)| *column).collect(),
        };
        self.names_users = self.tab == PROCESSES && columns.iter().any(|(column, _)| *column == Column::User);
        let order = (self.order, self.is_turned, self.tab == SUMS);
        match list::head(ui, place.line(0.0, list::HEAD), &columns, order, &desktop.words) {
            Some(Head::Sort(order)) => {
                self.is_turned = order == self.order && !self.is_turned;
                self.order = order;
            }
            Some(Head::Menu(spot)) => self.open_columns(ui, spot, desktop),
            None => {}
        }
        let name = ui.name(("list", self.tab));
        let below = place.line(list::HEAD, (place.area.height() - list::HEAD).max(0.0)).area;
        let shows = self.shows.take();
        let marks = (self.chosen.as_ref(), shows.as_ref());
        let seen = turn(ui, "tab", self.tab, |ui| {
            ui.at(name, below, |ui| list::show(ui, rows, &columns, marks, desktop)).inner
        });
        (self.focused, self.chosen_at) = (seen.focused, seen.chosen_at);
        match seen.did {
            Some(Did::Choose(key)) => self.chosen = Some(key),
            Some(Did::Open(key)) => {
                self.chosen = Some(key);
                self.open_about_chosen(desktop);
            }
            Some(Did::Menu(key, spot)) => self.open_row_menu(ui, spot, &key, false, desktop),
            Some(Did::Turn(key)) => self.turn(key),
            None => {}
        }
    }

    /// Everything about one of them, over the rest.
    fn over(&mut self, ui: &mut Ui, desktop: &Desktop) {
        let Some(about) = self.about.take() else { return };
        let known = self.watch.as_ref().and_then(plumora_busy::Watch::about);
        let known = known.as_ref().map(Option::as_deref);
        let user = self.people.name(about.process.user);
        let id = ui.name("about");
        let area = ui.area();
        let answer = ui.at(id, area, |ui| about.show(ui, known, &user, desktop)).inner;
        match answer {
            Some(crate::about::Answer::Close) => {
                ui.ctx.set_focus(None);
                ui.ctx.request_repaint();
            }
            Some(crate::about::Answer::Copy) => {
                self.copy_line(&about.row.key);
                self.about = Some(about);
            }
            None => self.about = Some(about),
        }
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
