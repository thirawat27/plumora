//! The window: how busy the computer is, the list, and the way to end what was chosen in it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use alovira::input::Key as Press;
use alovira::{Rect, Segmented, TextField, TextStyle, Ui, Weight, Widgets, vec2};
use plumora_busy::{Look, Wants, Watch};
use plumora_look::link::{Act, Spent, State, Topic};
use plumora_look::surface::{self, OwnWindow};
use plumora_look::words::{at, now, to_say};
use plumora_look::{Buttons, Desktop, Popup, Program, around, follow_arrows, layout, spot, told_text, turn};

use crate::ending::Ending;
use crate::gauges::{self, Gauges};
use crate::list;
use crate::places::Places;
use crate::rows::{Key, Order, Row, arrange, processes, processes_of, programs, sums};
use crate::sensors;

/// The name of its .desktop file.
pub const NAME: &str = "plumora-tasks";
const TITLE: &str = to_say("Task manager");
const EVERY: Duration = Duration::from_secs(2);
const AROUND: f32 = 20.0;
const TOP: f32 = 64.0;
const BAR: f32 = 36.0;
const GAP: f32 = 12.0;
const FOOT: f32 = 58.0;
/// The line below what was added up.
const NOTE: f32 = 40.0;
/// Of the room beside what is looked for.
const WIDE_TABS: f32 = 0.64;
/// While somebody looks at it, the daemon adds up more often.
const ADD_UP: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Tasks {
    watch: Option<Watch>,
    /// How many programs there were when it was told of them.
    installed: usize,
    look: Option<(u64, Arc<Look>)>,
    gauges: Gauges,
    tab: usize,
    wanted: String,
    order: Order,
    is_turned: bool,
    chosen: Option<Key>,
    ending: Option<Ending>,
    places: Places,
    /// What the daemon has added up since the login, and when it was asked for it.
    spent: Option<Spent>,
    asked: Option<Instant>,
}

/// What the window shows below its gauges.
const TABS: [&str; 4] = [to_say("Programs"), to_say("Processes"), to_say("Since login"), to_say("Sensors")];
const SUMS: usize = 2;
const SENSORS: usize = 3;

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
        self.places.popup()
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> surface::Look {
        self.places.draw(ui, self.look.as_ref().map(|(_, look)| &**look), &desktop.words)
    }

    fn popup_closed(&mut self) {
        self.places.close();
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        // There is nothing to choose between them, so that the keys move all of it.
        let by = if self.tab == SENSORS { sensors::moved(ui) } else { 0.0 };
        follow_arrows(ui);
        self.follow(ui, desktop);
        let whole = ui.area();
        let is_mirrored = desktop.words.is_from_right();
        let part = |from: f32, to: f32, top: f32, bottom: f32| {
            let (left, right) = if is_mirrored { (whole.max.x - to, whole.max.x - from) } else { (from, to) };
            let left = if is_mirrored { left } else { whole.min.x + left };
            let right = if is_mirrored { right } else { whole.min.x + right };
            Rect::from_min_max(vec2(left, top), vec2(right, bottom))
        };
        let (start, end) = (AROUND, whole.width() - AROUND);
        let title = desktop.words.say(TITLE);
        let (left, right) = Buttons::of(&desktop.settings, &desktop.words).room();
        let begin = start.max(if is_mirrored { right } else { left } + GAP);
        let room = whole.width() - AROUND - left - right;
        let title = layout(ui, title, &TextStyle::new(21.0).weight(Weight::Bold).max_lines(1), Some(room));
        let at = part(begin, begin + title.size.x, whole.min.y + 18.0, whole.min.y + TOP);
        let ink = ui.surface.text();
        ui.painter().text(at.min, &title, ink);
        let mut top = whole.min.y + TOP;
        self.gauges.show(ui, part(start, end, top, top + gauges::HIGH), desktop);
        top += gauges::HIGH + GAP;
        self.bar(ui, &part, (start, end), top, desktop);
        top += BAR + 6.0;
        if self.tab == SENSORS {
            let sensed = self.look.as_ref().and_then(|(_, look)| look.sensed.as_ref());
            let name = ui.name("sensors");
            turn(ui, "tab", self.tab, |ui| {
                ui.at(name, part(start, end, top + 6.0, whole.max.y), |ui| sensors::show(ui, sensed, by, desktop))
            });
            return;
        }
        let head = part(start, end, top, top + list::high_of_head());
        if let Some(order) = list::head(ui, head, (self.order, self.is_turned), self.tab == SUMS, desktop) {
            self.is_turned = order == self.order && !self.is_turned;
            self.order = order;
        }
        top += list::high_of_head();
        let foot = whole.max.y - if self.tab == SUMS { NOTE } else { FOOT };
        let rows = self.rows(desktop);
        let name = ui.name(("list", self.tab));
        let clicked = turn(ui, "tab", self.tab, |ui| {
            ui.at(name, part(start, end, top, foot), |ui| list::show(ui, &rows, self.chosen.as_ref(), desktop))
        });
        if let Some(key) = clicked.inner {
            self.chosen = Some(key);
        }
        let foot = part(start, end, foot, whole.max.y);
        if self.tab == SUMS {
            self.note(ui, foot, desktop);
        } else {
            self.foot(ui, &rows, foot, desktop);
        }
    }
}

impl Tasks {
    /// Takes the newest look, and comes back when there is another one.
    fn follow(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        if self.tab == SUMS && self.asked.is_none_or(|asked| asked.elapsed() >= ADD_UP) {
            self.asked = Some(Instant::now());
            desktop.act(Act::Spend);
        }
        let installed = desktop.programs.all();
        let watch = self.watch.get_or_insert_with(|| {
            self.installed = installed.len();
            Watch::begin(installed.to_vec(), EVERY)
        });
        if self.installed != installed.len() {
            self.installed = installed.len();
            watch.set_programs(installed.to_vec());
        }
        watch.want(Wants { sensors: self.tab == SENSORS, ..Wants::default() });
        let (number, look) = watch.now();
        if let Some(look) = look
            && self.look.as_ref().is_none_or(|(known, _)| *known != number)
        {
            if number > 1 {
                self.gauges.add(&look.reading.whole);
            }
            if self.ending.as_ref().is_some_and(|ending| ending.is_over(&look)) {
                self.ending = None;
            }
            self.look = Some((number, look));
        }
        let wait = self.look.as_ref().map(|(_, look)| look.next.saturating_duration_since(Instant::now()));
        // It takes a moment until it has looked.
        ui.ctx.request_repaint_after(wait.unwrap_or_default() + Duration::from_millis(60));
    }

    fn rows(&self, desktop: &Desktop) -> Vec<Row> {
        let Some((_, look)) = &self.look else { return Vec::new() };
        let called = |id: &str| desktop.programs.called(id).cloned();
        let mut rows = match self.tab {
            0 => programs(look, &called, &desktop.words),
            SUMS => self.spent.as_ref().map(|spent| sums(spent, &called, &desktop.words)).unwrap_or_default(),
            _ => processes(look, &called),
        };
        arrange(&mut rows, self.order, self.is_turned, &self.wanted);
        rows
    }

    fn bar(
        &mut self,
        ui: &mut Ui,
        part: &dyn Fn(f32, f32, f32, f32) -> Rect,
        (start, end): (f32, f32),
        top: f32,
        desktop: &Desktop,
    ) {
        let room = end - start - GAP;
        let wide = (WIDE_TABS * room).round();
        let mut names = TABS.map(|name| desktop.words.say(name));
        let is_mirrored = desktop.words.is_from_right();
        if is_mirrored {
            names.reverse();
        }
        let name = ui.name("kind");
        let before = self.tab;
        ui.at(name, part(start, start + wide, top, top + BAR), |ui| {
            // It always begins at the left.
            let turned = |tab: usize| if is_mirrored { TABS.len() - 1 - tab } else { tab };
            let mut tab = turned(self.tab);
            let tabs = ui.add(Segmented::new(&mut tab, &names).width(wide));
            self.tab = turned(tab);
            // It needs the arrows to the sides for itself.
            spot(ui, &tabs, true);
        });
        if before != self.tab {
            (self.chosen, self.ending) = (None, None);
        }
        if self.tab == SENSORS {
            return;
        }
        let rest = room - wide;
        let name = ui.name("search");
        let hint = desktop.words.say("Find a program");
        ui.at(name, part(end - rest, end, top, top + BAR), |ui| {
            around(ui, Rect::from_min_size(ui.cursor(), vec2(rest, BAR)));
            ui.add(TextField::new(hint, &mut self.wanted).search().width(rest));
        });
    }

    /// Since when it is counted, or why there is nothing.
    fn note(&self, ui: &mut Ui, place: Rect, desktop: &Desktop) {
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

    fn foot(&mut self, ui: &mut Ui, rows: &[Row], place: Rect, desktop: &Desktop) {
        let words = &desktop.words;
        let Some((number, look)) = &self.look else { return };
        let chosen = self.chosen.as_ref().and_then(|key| rows.iter().find(|row| row.key == *key));
        let can_place = chosen.is_some_and(|row| !processes_of(look, &row.key).is_empty()) && self.places.has_some();
        let placed = chosen.filter(|_| can_place);
        let placed = placed.and_then(|row| self.places.said((*number, look), &row.key, &row.name, words));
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
            self.places.open(ui, place_button.rect, (look, &row.key, &row.name), words);
        }
        let is_pressed = ui.ctx.input.take_key(Press::Delete);
        if let (true, Some(row)) = (can_end && (end.clicked || is_pressed), chosen) {
            let end = if is_deaf { Ending::at_once } else { Ending::ask };
            self.ending = Some(end(look, &row.key, &row.name));
            ui.ctx.request_repaint();
        }
    }
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
