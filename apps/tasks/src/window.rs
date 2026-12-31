//! The window: how busy the computer is, the list, and the way to end what was chosen in it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use alovira::input::Key as Press;
use alovira::{Rect, Segmented, TextField, TextStyle, Ui, Weight, Widgets, vec2};
use plumora_busy::{Look, Watch};
use plumora_look::surface::OwnWindow;
use plumora_look::words::to_say;
use plumora_look::{Buttons, Desktop, Program, around, follow_arrows, layout};

use crate::ending::Ending;
use crate::gauges::{self, Gauges};
use crate::list;
use crate::rows::{Key, Order, Row, arrange, processes, programs};

/// The name of its .desktop file.
pub const NAME: &str = "plumora-tasks";
const TITLE: &str = to_say("Task manager");
const EVERY: Duration = Duration::from_secs(2);
const AROUND: f32 = 20.0;
const TOP: f32 = 64.0;
const BAR: f32 = 36.0;
const GAP: f32 = 12.0;
const FOOT: f32 = 58.0;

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
}

impl Program for Tasks {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(TITLE).to_string();
        Some(OwnWindow { program: NAME, title, size: (860, 620), least: (620, 400) })
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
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
        let head = part(start, end, top, top + list::high_of_head());
        if let Some(order) = list::head(ui, head, self.order, self.is_turned, desktop) {
            self.is_turned = order == self.order && !self.is_turned;
            self.order = order;
        }
        top += list::high_of_head();
        let foot = whole.max.y - FOOT;
        let rows = self.rows(desktop);
        let name = ui.name(("list", self.tab));
        let clicked =
            ui.at(name, part(start, end, top, foot), |ui| list::show(ui, &rows, self.chosen.as_ref(), desktop));
        if let Some(key) = clicked.inner {
            self.chosen = Some(key);
        }
        self.foot(ui, &rows, part(start, end, foot, whole.max.y), desktop);
    }
}

impl Tasks {
    /// Takes the newest look, and comes back when there is another one.
    fn follow(&mut self, ui: &mut Ui, desktop: &Desktop) {
        let installed = desktop.programs.all();
        let watch = self.watch.get_or_insert_with(|| {
            self.installed = installed.len();
            Watch::begin(installed.to_vec(), EVERY)
        });
        if self.installed != installed.len() {
            self.installed = installed.len();
            watch.set_programs(installed.to_vec());
        }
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
        let mut rows = if self.tab == 0 { programs(look, &called, &desktop.words) } else { processes(look) };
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
        let half = 0.5 * (end - start - GAP);
        let names = [to_say("Programs"), to_say("Processes")].map(|name| desktop.words.say(name));
        let name = ui.name("kind");
        let before = self.tab;
        ui.at(name, part(start, start + half, top, top + BAR), |ui| {
            ui.add(Segmented::new(&mut self.tab, &names).width(half));
        });
        if before != self.tab {
            (self.chosen, self.ending) = (None, None);
        }
        let name = ui.name("search");
        let hint = desktop.words.say("Find a program");
        ui.at(name, part(end - half, end, top, top + BAR), |ui| {
            around(ui, Rect::from_min_size(ui.cursor(), vec2(half, BAR)));
            ui.add(TextField::new(hint, &mut self.wanted).search().width(half));
        });
    }

    fn foot(&mut self, ui: &mut Ui, rows: &[Row], place: Rect, desktop: &Desktop) {
        let words = &desktop.words;
        let Some((_, look)) = &self.look else { return };
        let chosen = self.chosen.as_ref().and_then(|key| rows.iter().find(|row| row.key == *key));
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
            (None, Some(row)) if !row.can_end => words.fill("{name} is needed here", &[("name", &row.name)]),
            _ => String::new(),
        };
        let is_waiting = ending.is_some_and(|ending| ending.failed.is_none()) && !is_deaf;
        let can_end = chosen.is_some_and(|row| row.can_end) && !is_waiting;
        let label = words.say(if is_deaf { to_say("End at once") } else { to_say("End") });
        let id = ui.name("end");
        let used: alovira::Vec2 = ui.ctx.get(id);
        let left = if words.is_from_right() { place.min.x } else { place.max.x - used.x };
        let at = Rect::from_min_size(vec2(left, place.min.y + 12.0), vec2(place.width(), 40.0));
        if can_end && used.x > 0.0 {
            around(ui, Rect::from_min_size(at.min, used));
        }
        let shown = ui.at(id.with("button"), at, |ui| ui.row(|ui| ui.enabled(can_end, |ui| ui.button(label).clicked)));
        let size = shown.inner.rect.size();
        if (size.x - used.x).abs() > 0.5 {
            ui.ctx.set(id, size);
            ui.ctx.request_relayout();
        }
        if !said.is_empty() {
            let style = TextStyle::new(13.5).max_lines(1);
            let text = layout(ui, &said, &style, Some(place.width() - used.x - 2.0 * GAP));
            let left = if words.is_from_right() { place.max.x - text.size.x } else { place.min.x };
            let ink = ui.surface.secondary();
            ui.painter().text(vec2(left, at.min.y + 0.5 * (size.y - text.size.y)), &text, ink);
        }
        let is_pressed = ui.ctx.input.take_key(Press::Delete);
        if let (true, Some(row)) = (can_end && (shown.inner.inner || is_pressed), chosen) {
            let end = if is_deaf { Ending::at_once } else { Ending::ask };
            self.ending = Some(end(look, &row.key, &row.name));
            ui.ctx.request_repaint();
        }
    }
}
