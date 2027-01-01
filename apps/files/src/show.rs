//! Draws one side: its files as pictures or as a list.

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Color, Corners, Icon as Sign, Motion, Rect, Scroll, TextStyle, Ui, Weight, rect, vec2};
use plumora_files::parts;
use plumora_look::files::{FOLDER, of_file};
use plumora_look::settings::FileOrder as Order;
use plumora_look::words::Words;
use plumora_look::{
    Desktop, Icon, Seen, button, hours, layout, rolls, shortened, show_icon, told, told_choice, told_text,
};

use crate::entry::{Entry, Place};
use crate::hands::REACH;
use crate::lay::Lay;
use crate::notice::why;
use crate::pane::{Pane, Pull};
use crate::shortcuts::shortcut_picture;
use crate::small::{size_text, write, write_end};
use crate::state::{Files, Goal};

pub const ROW: f32 = 34.0;
const HEAD: f32 = 28.0;
/// Of one picture with its name, at least.
const CELL: (f32, f32) = (116.0, 124.0);
const ICON: f32 = 60.0;
const PAD: f32 = 12.0;
/// Free at the sides of the list.
const BESIDE: f32 = 10.0;
/// How wide the numbers of a list are: the size, and the last change.
const SIZE: f32 = 84.0;
const TIME: f32 = 148.0;
const TEXT: TextStyle = TextStyle::new(13.5).max_lines(1);

impl Files {
    pub fn content(&mut self, ui: &mut Ui, lay: Lay, at: usize, desktop: &mut Desktop) {
        let number = self.tabs[self.at].sides[at].number;
        let has_two = self.tabs[self.at].sides.len() > 1;
        // It is put back below, whatever happens to the tabs in between.
        let spare = (self.at, at);
        let mut lay = lay;
        if has_two {
            let is_used = self.tabs[self.at].at == at;
            self.side_head(ui, lay.top(HEAD), at, is_used, desktop);
            lay = lay.below(HEAD);
        }
        if self.view.is_list {
            let head = lay.top(HEAD);
            self.head(ui, head.with(head.part(BESIDE, head.wide() - BESIDE)), number, desktop);
            lay = lay.below(HEAD);
        }
        let name = ui.name(("content", number));
        let (area, scroll) = rolls(lay.part(BESIDE, lay.wide() - BESIDE), BESIDE);
        ui.at(name, area, |ui| {
            ui.spacing = 0.0;
            self.files(ui, lay.with(area), spare, &scroll, desktop);
        });
    }

    fn side_head(&mut self, ui: &mut Ui, lay: Lay, at: usize, is_used: bool, desktop: &Desktop) {
        let title = crate::top::title_of(&self.tabs[self.at].sides[at].place, desktop);
        let place = lay.part(8.0, lay.wide() - 4.0);
        let response = button(ui, ("side", at), place, is_used);
        told_choice(ui, &response, place, &title, is_used);
        let ink = if is_used { ui.surface.text() } else { ui.surface.secondary() };
        write(ui, lay.with(place), (PAD, place.width() - 2.0 * PAD), &title, &TEXT.weight(Weight::Semibold), ink);
        if response.clicked {
            self.tabs[self.at].at = at;
            ui.ctx.set_focus(None);
        }
    }

    /// Above a list. A click sorts by it, and another one turns it round.
    fn head(&mut self, ui: &mut Ui, lay: Lay, number: u64, desktop: &mut Desktop) {
        let (from, widths) = columns(lay.wide());
        let mut all = vec![(Order::Name, "Name", lay.part(8.0, lay.wide() - from))];
        let mut end = PAD;
        for (order, name, wide) in widths {
            all.push((order, name, lay.at_end(end, end + wide)));
            end += wide;
        }
        for (order, name, place) in all {
            let text = desktop.words.say(name);
            let response = button(ui, ("head", number, name), place, false);
            told(ui, &response, place, text);
            let is_it = self.view.order == order;
            let ink = if is_it { ui.surface.text() } else { ui.surface.secondary() };
            let (style, inner) = (TextStyle::new(12.0).weight(Weight::Semibold), lay.with(place));
            let arrow = if self.view.is_turned { Sign::ChevronUp } else { Sign::ChevronDown };
            let begin = if order == Order::Name { PAD - 8.0 } else { 0.0 };
            let (used, at) = if order == Order::Name {
                let used = write(ui, inner, (begin, inner.wide() - 30.0), text, &style, ink);
                (used, inner.part(begin + used + 6.0, begin + used + 18.0))
            } else {
                let used = write_end(ui, inner, (8.0, inner.wide() - 26.0), text, &style, ink);
                (used, inner.at_end(8.0 + used + 4.0, 8.0 + used + 16.0))
            };
            if is_it && used > 0.0 {
                ui.painter().icon(at.center(), 11.0, arrow, ink);
            }
            if response.clicked {
                let mut view = self.view;
                view.is_turned = is_it && !view.is_turned;
                view.order = order;
                crate::settled::set_view(view, desktop);
                ui.ctx.set_focus(None);
            }
        }
    }

    fn files(&mut self, ui: &mut Ui, lay: Lay, (tab, side): (usize, usize), scroll: &Scroll, desktop: &mut Desktop) {
        let area = ui.area();
        let id = ui.name("ground");
        let response = ui.interact(id, area, ui.ctx.drag_sense());
        let pane = &mut self.tabs[tab].sides[side];
        let is_list = self.view.is_list;
        let columns = if is_list { 1 } else { (((area.width() - 2.0 * BESIDE) / CELL.0) as usize).max(1) };
        let high = if is_list { ROW } else { CELL.1 };
        pane.columns = columns;
        let scroll = || scroll.clone().id("files");
        if std::mem::take(&mut pane.goes_up) {
            scroll().scroll_to(ui, vec2(0.0, 0.0));
        }
        if let Some(at) = pane.shows.clone().and_then(|key| pane.at(&key)) {
            pane.shows = None;
            let top = (at / columns) as f32 * high;
            let now = scroll().offset(ui).y;
            let most = top.min(now.max(top + high - area.height()));
            scroll().scroll_to(ui, vec2(0.0, most.max(0.0)));
        }
        let count = pane.list.len();
        let mut spots = Vec::new();
        let rolled = scroll().offset(ui).y;
        scroll().show_rows(ui, high, count.div_ceil(columns), |ui, rows| {
            let wide = ui.available_width();
            for row in rows {
                let line = Lay::new(ui.allocate(vec2(wide, high)), lay.is_mirrored);
                let cell = wide / columns as f32;
                let all = (row * columns..count.min((row + 1) * columns)).enumerate();
                spots.extend(all.map(|(at, number)| (number, line.part(at as f32 * cell, (at + 1) as f32 * cell))));
            }
            let pane = &mut self.tabs[tab].sides[side];
            pane.spots = spots;
            if let Place::Folder(folder) = &pane.place {
                let goal = Goal::Folder(folder.clone());
                // The names in it come later, and count before it.
                self.goals.push((area, goal));
            }
            self.point(ui, &response, (tab, side), rolled, desktop);
            if let Some(pane) = self.tabs.get(tab).and_then(|tab| tab.sides.get(side)) {
                let spots = pane.spots.clone();
                for (number, place) in spots {
                    self.one(ui, lay.with(place), (tab, side), number, desktop);
                }
            }
        });
        let Some(pane) = self.tabs.get_mut(tab).and_then(|tab| tab.sides.get_mut(side)) else { return };
        if let Some(text) = empty(pane, &desktop.words) {
            let line = layout(ui, &text, &TextStyle::new(14.0).align(TextAlign::Center), Some(area.width() - 60.0));
            let at = rect(area.min.x + 30.0, area.center().y - 0.5 * line.size.y - 20.0, line.size.x, line.size.y);
            let ink = ui.surface.secondary();
            ui.painter().text(at.min, &line, ink);
            told_text(ui, "empty", at, &text);
        }
        if let (Pull::Around(from, _), true) = (&pane.pull, ui.ctx.input.down)
            && let Some(now) = ui.ctx.input.pointer
        {
            let from = *from - vec2(0.0, rolled);
            let around = Rect::from_min_max(from.min(now), from.max(now));
            if from.distance(now) > REACH {
                let accent = ui.ctx.theme.accent;
                ui.clipped(area, |ui| {
                    ui.painter().fill(around, Corners::Round(6.0), accent.alpha(0.16));
                    ui.painter().stroke(around, Corners::Round(6.0), 1.0, accent.alpha(0.7));
                });
            }
        }
        self.name(ui, area, (tab, side), desktop);
    }

    /// The field for another name.
    fn name(&mut self, ui: &mut Ui, room: Rect, (tab, side): (usize, usize), desktop: &mut Desktop) {
        let pane = &mut self.tabs[tab].sides[side];
        // What was just made gets its name as soon as it is there.
        if let Some(entry) = pane.names.as_ref().and_then(|name| pane.list.iter().find(|entry| entry.name == *name)) {
            pane.naming = Some(crate::naming::Naming::new(entry, ui.ctx.time()));
            pane.chosen.only(&entry.key.clone());
            (pane.shows, pane.names) = (Some(entry.key.clone()), None);
            ui.ctx.request_repaint();
        }
        let Some(key) = pane.naming.as_ref().map(|naming| naming.key.clone()) else { return };
        let can = ui.is_enabled() && self.menu.is_none();
        let (enter, escape) = (can && ui.ctx.input.take_key(Key::Enter), can && ui.ctx.input.take_key(Key::Escape));
        let is_list = self.view.is_list;
        let number = pane.at(&key);
        let spot = pane.spots.iter().find(|(at, _)| Some(*at) == number).map(|(_, place)| *place);
        if let (Some(naming), Some(place)) = (&mut pane.naming, spot) {
            let at = if is_list {
                let (from, _) = columns(place.width());
                Lay::new(place, desktop.words.is_from_right()).part(PAD + 32.0, place.width() - from)
            } else {
                rect(place.min.x, place.min.y + 12.0 + ICON, place.width(), 34.0)
            };
            naming.show(ui, at, room, desktop);
        }
        if escape {
            self.tabs[tab].sides[side].naming = None;
            ui.ctx.set_focus(None);
        } else if enter {
            self.finish_naming((tab, side), true, desktop);
            if self.tabs[tab].sides[side].naming.is_none() {
                ui.ctx.set_focus(None);
            }
        }
    }

    fn one(&mut self, ui: &mut Ui, lay: Lay, (tab, side): (usize, usize), number: usize, desktop: &Desktop) {
        let pane = &self.tabs[tab].sides[side];
        let Some(entry) = pane.list.get(number).cloned() else { return };
        let is_chosen = pane.chosen.has(&entry.key);
        let is_named = pane.naming.as_ref().is_some_and(|naming| naming.key == entry.key);
        let is_marked = pane.chosen.last() == Some(entry.key.as_os_str()) && pane.chosen.count() > 1;
        let pointer = ui.ctx.input.pointer.filter(|_| !ui.ctx.input.down && !ui.ctx.input.touch);
        let is_hovered = ui.is_enabled()
            && pointer.is_some_and(|at| lay.area.contains(at) && ui.clip().contains(at))
            && self.menu.is_none();
        let ground = lay.area.shrink(1.0);
        let id = ui.name(("file", &entry.key));
        let light = if is_chosen { 1.0 } else { f32::from(u8::from(is_hovered)) * 0.45 };
        let light = ui.ctx.animate(id.with("light"), light, Motion::SMOOTH);
        let accent = ui.ctx.theme.accent;
        if light > 0.0 {
            let color =
                if is_chosen { accent.fade(if ui.ctx.theme.dark { 0.5 } else { 0.18 }) } else { ui.surface.fill() };
            ui.painter().fill(ground, 12.0, color.fade(light));
        }
        if is_marked {
            ui.painter().stroke(ground, 12.0, 1.0, accent.alpha(0.6));
        }
        if entry.is_folder && entry.trashed.is_none() {
            self.goal(ui, ground, Goal::Folder(entry.path.clone()));
        }
        let is_away = self.cut.contains(&entry.path)
            || self.carry.as_ref().is_some_and(|carry| carry.paths.contains(&entry.path));
        let seen = if is_away {
            0.45
        } else if entry.is_hidden() {
            0.7
        } else {
            1.0
        };
        ui.faded(seen, |ui| {
            if self.view.is_list {
                self.row(ui, lay, &entry, is_named, desktop);
            } else {
                self.cell(ui, lay, &entry, is_named, desktop);
            }
        });
        let size = if entry.is_folder { String::new() } else { size_text(entry.size) };
        let told = [entry.title.as_str(), &entry.note, &size];
        let told = told.into_iter().filter(|it| !it.is_empty()).collect::<Vec<_>>().join(", ");
        let response = alovira::Response::idle(id, lay.area);
        told_choice(ui, &response, lay.area, &told, is_chosen);
    }

    fn cell(&mut self, ui: &mut Ui, lay: Lay, entry: &Entry, is_named: bool, desktop: &Desktop) {
        let place = lay.area;
        let icon = rect((place.center().x - 0.5 * ICON).round(), place.min.y + 9.0, ICON, ICON);
        self.picture(ui, icon.expand2(vec2(14.0, 0.0)), icon, entry, desktop);
        if is_named {
            return;
        }
        let wide = place.width() - 14.0;
        let style = TextStyle::new(13.0).align(TextAlign::Center).max_lines(2);
        let text = shortened(ui, split(entry), &style, wide);
        let ink = ui.surface.text();
        ui.painter().text(vec2((place.center().x - 0.5 * wide).round(), icon.max.y + 6.0), &text, ink);
    }

    fn row(&mut self, ui: &mut Ui, lay: Lay, entry: &Entry, is_named: bool, desktop: &Desktop) {
        let (from, widths) = columns(lay.wide());
        let icon = Rect::from_center_size(lay.part(PAD, PAD + 24.0).center(), vec2(24.0, 24.0));
        self.picture(ui, icon, icon, entry, desktop);
        let quiet = ui.surface.secondary();
        let mut end = PAD;
        for (order, _, wide) in widths {
            let text = match order {
                Order::Size if entry.is_folder => "–".to_string(),
                Order::Size => size_text(entry.size),
                _ => entry.time.map(|time| time_text(time, desktop)).unwrap_or_default(),
            };
            let style = TextStyle::new(13.0);
            write_end(ui, lay.with(lay.at_end(end, end + wide)), (8.0, wide - 8.0), &text, &style, quiet);
            end += wide;
        }
        if is_named {
            return;
        }
        let begin = PAD + 34.0;
        let most = lay.wide() - from - begin;
        let text = shortened(ui, split(entry), &TEXT, most);
        let ink = ui.surface.text();
        ui.painter().text(lay.text(begin, text.size), &text, ink);
        let used = text.size.x + 14.0;
        if !entry.note.is_empty() {
            write(ui, lay, (begin + used, most - used), &entry.note, &TextStyle::new(12.0), quiet);
        }
    }

    /// A picture shows itself. `room` is for it, and `icon` for the drawing of all others.
    fn picture(&mut self, ui: &mut Ui, room: Rect, icon: Rect, entry: &Entry, desktop: &Desktop) {
        let drawing = if entry.is_folder {
            shortcut_picture(&self.shortcuts, &entry.path).unwrap_or(FOLDER)
        } else {
            of_file(entry.name.as_ref())
        };
        let is_photo = !entry.is_folder && drawing.name == "file-picture" && !self.is_distant(&entry.path);
        let seen = if is_photo {
            self.photos.show(ui, room, if room.height() > 30.0 { 6.0 } else { 3.0 }, (&entry.path, entry.time))
        } else {
            Seen::Nothing
        };
        let mut at = icon;
        match seen {
            Seen::At(place) => {
                // A white picture on a white ground has an edge as well.
                let line = ui.surface.text().fade(0.12);
                ui.painter().stroke(place, 6.0, 1.0, line);
                at = place;
            }
            _ => show_icon(ui, icon, &Icon::Drawing(drawing)),
        }
        if entry.is_link && icon.height() > 30.0 {
            let end = if desktop.words.is_from_right() { at.min.x + 8.0 } else { at.max.x - 8.0 };
            let place = Rect::from_center_size(vec2(end, at.max.y - 8.0), vec2(18.0, 18.0));
            ui.painter().fill(place, Corners::Capsule, Color::WHITE);
            ui.painter().stroke(place, Corners::Capsule, 1.0, Color::BLACK.fade(0.15));
            ui.painter().icon(place.center(), 11.0, Sign::Link, Color::hex(0x33_33_44));
        }
    }

    /// Reading it only for a picture of it would take long.
    pub fn is_distant(&self, path: &std::path::Path) -> bool {
        self.world.distant.iter().any(|it| path.starts_with(&it.place))
    }
}

/// The end of a name stays in sight. Folders have none.
fn split(entry: &Entry) -> (&str, &str) {
    if entry.is_folder { (&entry.title, "") } else { parts(&entry.title) }
}

/// How much of the end the numbers of a list take, and each of them from the end on.
fn columns(wide: f32) -> (f32, Vec<(Order, &'static str, f32)>) {
    let mut all = Vec::new();
    if wide > 440.0 {
        all.push((Order::Time, plumora_look::words::to_say("Last change"), TIME));
    }
    if wide > 280.0 {
        all.push((Order::Size, plumora_look::words::to_say("Size"), SIZE));
    }
    (all.iter().map(|(_, _, wide)| wide).sum::<f32>() + PAD, all)
}

/// With the hour if it was today, and else with the year.
pub fn time_text(time: std::time::SystemTime, desktop: &Desktop) -> String {
    let seconds = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(since) => since.as_secs().cast_signed(),
        Err(before) => -before.duration().as_secs().cast_signed(),
    };
    let Some(at) = plumora_look::words::at(seconds) else { return String::new() };
    let words = &desktop.words;
    let time = at.time();
    if at.date() == plumora_look::words::now().date() {
        let time = words.time(time, hours(&desktop.settings, words), false);
        return words.fill("today, {time}", &[("time", &time)]);
    }
    words.short_date(at.date())
}

/// What stands where no files are.
fn empty(pane: &Pane, words: &Words) -> Option<String> {
    if !pane.list.is_empty() {
        return None;
    }
    if let Some(wrong) = pane.wrong {
        return Some(why(wrong, words.say("This folder cannot be read."), words));
    }
    if pane.is_busy {
        // A folder is there at once, so nothing has to flicker.
        return matches!(pane.place, Place::Found(..)).then(|| words.say("Looks for it …").to_string());
    }
    let text = match &pane.place {
        Place::Folder(_) if pane.names().is_empty() => words.say("This folder is empty"),
        Place::Folder(_) => words.say("There are only hidden files here"),
        Place::Trash => words.say("The trash is empty"),
        Place::Found(..) => words.say("Nothing was found"),
    };
    Some(text.to_string())
}
