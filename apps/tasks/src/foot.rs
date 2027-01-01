//! What is below the list: what there is to say about the chosen one, and the way to end it.

use alovira::input::Key as Press;
use alovira::{Rect, TextStyle, Ui, Widgets, vec2};
use plumora_busy::How;
use plumora_look::surface::Side;
use plumora_look::words::{at, now, to_say};
use plumora_look::{Desktop, around, layout, told_text};

use crate::ending::Ending;
use crate::rows::{Row, processes_of};
use crate::state::Tasks;

const GAP: f32 = 12.0;

impl Tasks {
    /// Since when it is counted, or why there is nothing.
    pub fn note(&self, ui: &mut Ui, place: Rect, desktop: &Desktop) {
        let words = &desktop.words;
        let said = match self.spent.as_ref().and_then(|spent| at(spent.since)) {
            Some(since) => {
                let hours = plumora_look::hours(&desktop.settings, words);
                let (day, today) = (since.date(), now().date());
                let time = words.time(since.time(), hours, false);
                let whole = || words.fill("{day}, {time}", &[("day", &words.near(day, today)), ("time", &time)]);
                let since = if day == today { time.clone() } else { whole() };
                words.fill("Added up since {time}. It is forgotten when you log out", &[("time", &since)])
            }
            None => words.say("Nothing is added up, because the daemon of the desktop is not there.").into(),
        };
        let text = layout(ui, &said, &TextStyle::new(12.5).max_lines(1), Some(place.width()));
        let left = if words.is_from_right() { place.max.x - text.size.x } else { place.min.x };
        let at = vec2(left, place.center().y - 0.5 * text.size.y);
        let ink = ui.surface.secondary();
        ui.painter().text(at, &text, ink);
        told_text(ui, "since", Rect::from_min_size(at, text.size), &said);
    }

    pub fn foot(&mut self, ui: &mut Ui, rows: &[Row], place: Rect, desktop: &Desktop) {
        let words = &desktop.words;
        let Some((number, look)) = &self.look else { return };
        let chosen = self.chosen.as_ref().and_then(|key| rows.iter().find(|row| row.key == *key));
        let can_place = chosen.is_some_and(|row| !processes_of(look, &row.key).is_empty()) && self.places.has_some();
        let placed = chosen.filter(|_| can_place);
        let placed = placed.and_then(|row| self.places.said((*number, look), &row.key, &row.name, words));
        let failed = self.failed.as_ref().filter(|(key, _)| self.chosen.as_ref() == Some(key));
        let placed = failed.map(|(_, why)| why.clone()).or(placed);
        let ending = self.ending.as_ref().filter(|ending| self.chosen.as_ref() == Some(&ending.key));
        let is_deaf = ending.is_some_and(Ending::is_deaf);
        let said = match (ending, chosen) {
            (Some(ending), _) => match &ending.failed {
                Some(why) => words.fill("{name} cannot be ended: {why}", &[("name", &ending.name), ("why", why)]),
                None if is_deaf => {
                    words.fill("{name} does not answer. What is not saved in it is lost", &[("name", &ending.name)])
                }
                None => words.fill("{name} is asked to end …", &[("name", &ending.name)]),
            },
            (None, Some(row)) => placed.unwrap_or_else(|| {
                if row.can_end { String::new() } else { words.fill("{name} is needed here", &[("name", &row.name)]) }
            }),
            (None, None) => String::new(),
        };
        let is_waiting = ending.is_some_and(|ending| ending.failed.is_none()) && !is_deaf;
        let can_end = chosen.is_some_and(|row| row.can_end) && !is_waiting;
        let label = words.say(if is_deaf { to_say("End at once") } else { to_say("End") });
        let id = ui.name("end");
        let used: alovira::Vec2 = ui.ctx.get(id);
        let left = if words.is_from_right() { place.min.x } else { place.max.x - used.x };
        let at = Rect::from_min_size(vec2(left, place.min.y + 12.0), vec2(place.width(), 40.0));
        let places = words.say("Processors…");
        let shown = ui.at(id.with("button"), at, |ui| {
            ui.row(|ui| {
                let mut one = |can: bool, label: &str| {
                    // Of the last picture.
                    let id = ui.name(("place", label));
                    let used: alovira::Vec2 = ui.ctx.get(id);
                    if can && used.x > 0.0 {
                        around(ui, Rect::from_min_size(ui.cursor(), used));
                    }
                    let response = ui.enabled(can, |ui| ui.button(label));
                    ui.ctx.set(id, response.rect.size());
                    response
                };
                // The one that ends is at the edge.
                if words.is_from_right() {
                    let end = one(can_end, label);
                    (end, one(can_place, places))
                } else {
                    let place = one(can_place, places);
                    (one(can_end, label), place)
                }
            })
        });
        let size = shown.inner.rect.size();
        let (end, place_button) = shown.inner.inner;
        if (size.x - used.x).abs() > 0.5 {
            ui.ctx.set(id, size);
            ui.ctx.request_relayout();
        }
        if !said.is_empty() {
            let style = TextStyle::new(13.5).max_lines(1);
            let text = layout(ui, &said, &style, Some(place.width() - used.x - 2.0 * GAP));
            let left = if words.is_from_right() { place.max.x - text.size.x } else { place.min.x };
            let ink = ui.surface.secondary();
            let at = vec2(left, at.min.y + 0.5 * (size.y - text.size.y));
            ui.painter().text(at, &text, ink);
            told_text(ui, "said", Rect::from_min_size(at, text.size), &said);
        }
        if let (true, Some(row)) = (place_button.clicked, chosen) {
            self.places.open(ui, (place_button.rect, Side::Above), (look, &row.key, &row.name), words);
        }
        // Under the details nothing may end.
        let is_pressed = self.about.is_none() && ui.ctx.input.take_key(Press::Delete);
        if let (true, Some(row)) = (can_end && (end.clicked || is_pressed), chosen) {
            self.end(row, if is_deaf { How::AtOnce } else { How::Asks }, words);
            ui.ctx.request_repaint();
        }
    }
}
