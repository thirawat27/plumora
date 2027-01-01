//! What is above the list: the pages, the field in which somebody looks for something, and how often the numbers change.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Rect, Segmented, TextField, TextStyle, Ui, vec2};
use plumora_look::{Desktop, around, button, layout_line, spot, told};

use crate::columns::{Column, USUAL};
use crate::lay::{Lay, write};
use crate::menus::{Of, seconds};
use crate::state::{PROCESSES, SENSORS, SUMS, TABS, Tasks};

pub const HIGH: f32 = 36.0;
const GAP: f32 = 10.0;
/// The least that the field needs beside the pages.
const LEAST: f32 = 170.0;
const WORD: TextStyle = TextStyle::new(13.0).max_lines(1);

impl Tasks {
    /// Says how high it is: in a narrow window the field is below the pages.
    pub fn bar(&mut self, ui: &mut Ui, place: Lay, desktop: &Desktop) -> f32 {
        let words = &desktop.words;
        let row = place.line(0.0, HIGH);
        let id = ui.name("kind");
        // Of the last picture.
        let used: f32 = ui.ctx.get(id.with("wide"));
        let wide = if used > 0.0 { used.min(row.wide()) } else { row.wide() };
        let mut names = TABS.map(|name| words.say(name));
        if row.is_mirrored {
            names.reverse();
        }
        let (mut tab, mut now) = (self.tab, used);
        // All of the row is its room, so that it can grow again with the window.
        let room = Rect::from_min_size(row.part(0.0, wide).area.min, row.area.size());
        ui.at(id, room, |ui| {
            // It always begins at the left.
            let turned = |tab: usize| if row.is_mirrored { TABS.len() - 1 - tab } else { tab };
            let mut shown = turned(tab);
            let tabs = ui.add(Segmented::new(&mut shown, &names).fit());
            now = tabs.rect.width();
            tab = turned(shown);
            // It needs the arrows to the sides for itself.
            spot(ui, &tabs, true);
        });
        if (now - used).abs() > 0.5 {
            ui.ctx.set(id.with("wide"), now);
            ui.ctx.request_relayout();
        }
        if tab != self.tab {
            self.go_to_tab(tab);
        }
        if self.tab > SUMS {
            self.field = None;
            return HIGH;
        }
        let switch = if self.tab == PROCESSES { self.wide_of_switch(ui, desktop) + GAP } else { 0.0 };
        let is_narrow = wide + GAP + LEAST + switch > row.wide();
        let (row, from, high) =
            if is_narrow { (place.line(HIGH + 8.0, HIGH), 0.0, 2.0 * HIGH + 8.0) } else { (row, wide + GAP, HIGH) };
        if self.tab == PROCESSES {
            self.switch(ui, row.at_end(0.0, switch - GAP), desktop);
        }
        let name = ui.name("search");
        let hint = words.say("Find a program");
        let place = row.part(from, row.wide() - switch).area;
        ui.at(name, place, |ui| {
            around(ui, Rect::from_min_size(ui.cursor(), vec2(place.width(), HIGH)));
            let field = ui.add(TextField::new(hint, &mut self.wanted).search().width(place.width()));
            self.field = Some(field.id);
            if std::mem::take(&mut self.seeks) {
                ui.ctx.move_focus_to(field.id);
            }
        });
        high
    }

    pub fn go_to_tab(&mut self, tab: usize) {
        self.tab = tab.min(SENSORS);
        (self.chosen, self.ending, self.failed, self.shows) = (None, None, None, None);
        if self.tab != PROCESSES && !USUAL.contains(&self.order) && self.order != Column::Name {
            // Programs have no such column.
            (self.order, self.is_turned) = (Column::default(), false);
        }
    }

    fn wide_of_switch(&self, ui: &mut Ui, desktop: &Desktop) -> f32 {
        layout_line(ui, desktop.words.say("As a tree"), &WORD, 140.0).size.x.ceil() + 48.0
    }

    /// Whether the processes stand below those that have started them.
    fn switch(&mut self, ui: &mut Ui, place: Lay, desktop: &Desktop) {
        let name = desktop.words.say("As a tree");
        let is_on = self.kept.is_tree;
        let color = if is_on { ui.ctx.theme.accent.fade(0.22) } else { ui.surface.fill() };
        ui.painter().fill(place.area, 12.0, color);
        let response = button(ui, "tree", place.area, false);
        ui.describe(|| AccessNode::new(response.id, Role::Switch, place.area, name).toggled(is_on));
        let ink = if is_on { ui.surface.text() } else { ui.surface.secondary() };
        ui.painter().icon(place.part(12.0, 28.0).area.center(), 16.0, Icon::List, ink);
        write(ui, place.part(36.0, place.wide() - 6.0), name, &WORD, ink);
        if response.clicked {
            self.turn_tree();
        }
    }

    /// The button at the end of the title: how often the numbers change, or that they rest. It opens the menu for that.
    pub fn pace(&mut self, ui: &mut Ui, place: Lay, desktop: &Desktop) {
        let words = &desktop.words;
        let (text, icon) = if self.rests {
            (words.say("Paused").to_string(), Icon::Pause)
        } else {
            (words.fill("Every {seconds} s", &[("seconds", &seconds(self.kept.every))]), Icon::Clock)
        };
        let line = layout_line(ui, &text, &WORD, 150.0);
        let wide = line.size.x.ceil() + 42.0;
        if wide > place.wide() {
            return;
        }
        let place = place.at_end(0.0, wide);
        let is_open = self.menu.as_ref().is_some_and(|open| matches!(open.of, Of::Options));
        if self.rests {
            let color = ui.ctx.theme.accent.fade(0.22);
            ui.painter().fill(place.area, 12.0, color);
        }
        let response = button(ui, "pace", place.area, is_open);
        told(ui, &response, place.area, &text);
        let ink = if self.rests { ui.surface.text() } else { ui.surface.secondary() };
        ui.painter().icon(place.part(10.0, 26.0).area.center(), 14.0, icon, ink);
        let inner = place.part(32.0, wide);
        ui.painter().text(inner.text(line.size), &line, ink);
        if response.clicked {
            self.open_options(ui, place.area, words);
        }
    }
}
