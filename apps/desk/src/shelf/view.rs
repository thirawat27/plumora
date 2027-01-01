//! Draws the panel of the shelf.

use std::ffi::OsString;
use std::time::{Duration, Instant};

use alovira::access::{AccessNode, Role};
use alovira::text::TextAlign;
use alovira::{Color, Corners, Icon as Sign, Motion, Rect, Sense, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_files::parts;
use plumora_look::programs::home;
use plumora_look::surface::{Area, Look};
use plumora_look::words::to_say;
use plumora_look::{
    CALLS, Desktop, Photos, Seen, button, ground, layout, panel, rise, rolls, shortened, show_icon, told, told_heading,
    told_text,
};

use super::sheet::{FOOT, HEAD, PAD, ROW, Sheet};
use super::state::Shelf;
use super::store::{Item, Kind};

const CORNERS: f32 = 18.0;
const ICON: f32 = 40.0;
const CROSS: f32 = 26.0;
/// How often an open panel looks whether something has come, and whether it may go.
const SOON: Duration = Duration::from_millis(60);
const LATER: Duration = Duration::from_millis(300);
/// So long the button waits for the second click, in seconds.
const ASKS: f64 = 5.0;

const TITLE: TextStyle = TextStyle::new(15.0).weight(Weight::Semibold).max_lines(1);
const NAME: TextStyle = TextStyle::new(13.5).max_lines(1);
const TEXT: TextStyle = TextStyle::new(13.5).max_lines(2);
const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);
const WORD: TextStyle = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);

impl Shelf {
    pub fn draw(&mut self, ui: &mut Ui, desktop: &Desktop) -> Look {
        let looks = self.hear();
        let sheet = Sheet::new(ui.area(), self.store.items.len(), desktop.words.is_from_right());
        self.rest(ui, sheet.panel);
        if self.open.is_none() {
            return Look { input: Some(Vec::new()), blurred: Vec::new() };
        }
        if looks {
            ui.ctx.request_repaint_after(SOON);
        }
        rise(ui, |ui| {
            self.show(ui, &sheet, desktop);
            if ui.ctx.input.focused {
                self.press(ui, desktop);
            }
            let (min, size) = (sheet.panel.min, sheet.panel.size());
            let whole = Area::new(min.x as i32, min.y as i32, size.x as i32, size.y as i32);
            Look { input: Some(vec![whole]), blurred: vec![whole] }
        })
    }

    /// It goes by itself when only something that was pulled has opened it.
    fn rest(&mut self, ui: &mut Ui, place: Rect) {
        let Some(open) = &mut self.open else { return };
        let is_pointed = ui.ctx.input.pointer.is_some_and(|pointer| place.contains(pointer));
        if is_pointed && ui.ctx.input.down {
            // Somebody uses it.
            open.is_kept = true;
        }
        if open.is_kept {
            return;
        }
        if open.is_over || open.is_away || is_pointed {
            open.until = open.until.max(Instant::now() + LATER);
        }
        if open.until <= Instant::now() {
            self.close();
        } else {
            ui.ctx.request_repaint_after(LATER);
        }
    }

    fn show(&mut self, ui: &mut Ui, sheet: &Sheet, desktop: &Desktop) {
        panel(ui, sheet.panel, CORNERS);
        if self.open.as_ref().is_some_and(|open| open.is_over) {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(sheet.panel, CORNERS, accent.fade(0.1));
            ui.painter().stroke(sheet.panel.shrink(1.0), CORNERS - 1.0, 2.0, accent);
        }
        self.show_head(ui, sheet, desktop);
        if self.store.items.is_empty() {
            return show_empty(ui, sheet, desktop);
        }
        let mut photos = self.photos.take();
        let keys = self.store.keys();
        let mut gone = None;
        let list = sheet.list();
        let (around, scroll) = rolls(list, PAD);
        let scroll = || scroll.clone().id("list");
        let id = ui.name("shelf");
        ui.at(id, around, |ui| {
            if let Some(number) = self.shows.take() {
                let (top, now) = (number as f32 * ROW, scroll().offset(ui));
                scroll().scroll_to(ui, vec2(now.x, now.y.clamp((top + ROW - list.height()).max(0.0), top)));
            }
            scroll().show(ui, |ui| {
                ui.spacing = 0.0;
                for key in &keys {
                    let place = ui.allocate(vec2(ui.available_width(), ROW));
                    if self.show_item(ui, sheet, place, key, &mut photos, desktop) {
                        gone = Some(key.clone());
                    }
                }
            });
        });
        self.photos = photos;
        if let Some(key) = gone {
            self.remove(&[key]);
        }
        self.show_foot(ui, sheet, desktop);
    }

    fn show_head(&mut self, ui: &mut Ui, sheet: &Sheet, desktop: &Desktop) {
        let words = &desktop.words;
        let wide = sheet.panel.width() - 2.0 * PAD - CROSS - 8.0;
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let title = sheet.along(sheet.panel, PAD + 4.0, 12.0, vec2(wide, 20.0));
        write(ui, sheet, title, words.say(NAMED), &TITLE, ink);
        told_heading(ui, "title", title, words.say(NAMED));
        let note = sheet.along(sheet.panel, PAD + 4.0, 33.0, vec2(wide, 17.0));
        let (text, color) = match self.wrong {
            Some(wrong) => (words.say(wrong), CALLS),
            None => (words.say(to_say("Pull things here, and out again")), quiet),
        };
        write(ui, sheet, note, text, &NOTE, color);
        told_text(ui, "note", note, text);
        let start = sheet.panel.width() - PAD - CROSS + 4.0;
        let cross = sheet.along(sheet.panel, start, 12.0, Vec2::splat(CROSS));
        let response = button(ui, "close", cross, false);
        told(ui, &response, cross, words.say("Close"));
        ui.painter().icon(cross.center(), 13.0, Sign::Close, ink);
        if response.clicked {
            self.close();
        }
    }

    /// Says whether it is to go from here.
    fn show_item(
        &mut self,
        ui: &mut Ui,
        sheet: &Sheet,
        place: Rect,
        key: &OsString,
        photos: &mut Option<Photos>,
        desktop: &Desktop,
    ) -> bool {
        let Some(item) = self.store.item(key).cloned() else { return false };
        let words = &desktop.words;
        let cell = rect(place.min.x, place.min.y + 1.0, place.width(), ROW - 2.0);
        let id = ui.name(("item", key));
        let response = ui.interact(id, cell, Sense::Drag);
        let icon = sheet.along(cell, 8.0, (cell.height() - ICON) / 2.0, Vec2::splat(ICON));
        let cross = sheet.along(cell, cell.width() - CROSS - 6.0, (cell.height() - CROSS) / 2.0, Vec2::splat(CROSS));
        let is_on_cross = cross.contains(ui.ctx.input.press_origin) && (response.held || response.released);
        if !is_on_cross {
            self.point(ui, &response, key, icon.min, desktop);
        }
        let (is_chosen, is_missing) = (self.chosen.has(key), self.is_missing(&item));
        let light = if is_chosen { 1.0 } else { f32::from(u8::from(response.hovered)) * 0.4 };
        let light = ui.ctx.animate(id.with("light"), light, Motion::SMOOTH);
        if light > 0.0 {
            let tint = if is_chosen { ui.ctx.theme.accent.fade(0.24) } else { ui.surface.fill() };
            ui.painter().fill(cell, Corners::Round(12.0), tint.fade(light));
        }
        let note = match item.kind {
            _ if is_missing => words.say(to_say("Not there any more")).to_string(),
            Kind::File => folder_of(&item),
            Kind::Text => words.say("Text").to_string(),
            Kind::Picture => words.say("Picture").to_string(),
        };
        ui.faded(if is_missing { 0.5 } else { 1.0 }, |ui| {
            self.show_sign(ui, icon, &item, photos);
            let wide = cell.width() - ICON - CROSS - 30.0;
            let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
            let line = |top: f32, high: f32| sheet.along(cell, ICON + 18.0, top, vec2(wide, high));
            if item.kind == Kind::Text {
                write(ui, sheet, line(0.0, cell.height()), &item.title, &TEXT, ink);
            } else {
                let room = line(8.0, 20.0);
                let text = shortened(ui, parts(&item.title), &NAME, wide);
                let left = if sheet.is_mirrored { room.max.x - text.size.x } else { room.min.x };
                ui.painter().text(vec2(left.round(), room.min.y.round()), &text, ink);
                write(ui, sheet, line(28.0, 17.0), &note, &NOTE, quiet);
            }
        });
        ui.describe(|| AccessNode::new(id, Role::ListItem, cell, &item.title).value(note.clone()).selected(is_chosen));
        let remove = button(ui, ("remove", key), cross, false);
        let name = words.fill("Take “{name}” off the shelf", &[("name", &item.title)]);
        told(ui, &remove, cross, &name);
        let quiet = ui.surface.secondary();
        ui.painter().icon(cross.center(), 12.0, Sign::Close, quiet);
        remove.clicked
    }

    fn show_sign(&self, ui: &mut Ui, place: Rect, item: &Item, photos: &mut Option<Photos>) {
        let icon = self.icon(item);
        let is_photo = matches!(&icon, plumora_look::Icon::Drawing(it) if it.name == "file-picture");
        if let Some(there) = self.there.get(&item.path).copied().flatten().filter(|_| is_photo) {
            // The panel looks for itself, so that nothing has to wake the program.
            let seen = photos.get_or_insert_with(|| Photos::new(|| {})).show(ui, place, 6.0, (&item.path, there.time));
            match seen {
                Seen::At(at) => return ui.painter().stroke(at, 6.0, 1.0, Color::WHITE.fade(0.4)),
                Seen::Later => ui.ctx.request_repaint_after(SOON),
                Seen::Nothing => {}
            }
        }
        show_icon(ui, place, &icon);
    }

    fn show_foot(&mut self, ui: &mut Ui, sheet: &Sheet, desktop: &Desktop) {
        let words = &desktop.words;
        let now = ui.ctx.time();
        self.clears = self.clears.filter(|until| *until > now);
        let foot = rect(sheet.panel.min.x + PAD, sheet.panel.max.y - FOOT + 8.0, sheet.panel.width() - 2.0 * PAD, 34.0);
        let wide = (foot.width() - 8.0) / 2.0;
        let all = sheet.along(foot, 0.0, 0.0, vec2(wide, foot.height()));
        let clear = sheet.along(foot, wide + 8.0, 0.0, vec2(wide, foot.height()));
        ground(ui, all);
        let response = button(ui, "all", all, false);
        let text = words.say(to_say("Take all"));
        told(ui, &response, all, text);
        let ink = ui.surface.text();
        center(ui, all, text, ink);
        if Self::is_lifted(ui, &response) && self.ask.is_none() && !self.open.as_ref().is_some_and(|it| it.is_away) {
            self.take_out(ui, None, Vec2::splat(ICON / 2.0));
        } else if response.clicked {
            self.chosen.set(self.store.keys());
        }
        ground(ui, clear);
        let response = button(ui, "clear", clear, false);
        let text = if self.clears.is_some() { to_say("Really clear?") } else { to_say("Clear all") };
        told(ui, &response, clear, words.say(text));
        center(ui, clear, words.say(text), if self.clears.is_some() { CALLS } else { ink });
        if response.clicked {
            // Files are somewhere else as well, but not what was saved here.
            if self.clears.is_none() && self.store.items.iter().any(Item::is_own) {
                self.clears = Some(now + ASKS);
                ui.ctx.request_repaint_after(Duration::from_secs_f64(ASKS + 0.1));
            } else {
                self.remove(&self.store.keys());
            }
        }
    }
}

const NAMED: &str = to_say("Shelf");

fn show_empty(ui: &mut Ui, sheet: &Sheet, desktop: &Desktop) {
    let panel = sheet.panel;
    let room = rect(panel.min.x + PAD, panel.min.y + HEAD, panel.width() - 2.0 * PAD, panel.height() - HEAD - PAD);
    ground(ui, room);
    let text = desktop.words.say(to_say("Files, pictures and texts can wait here for their new place"));
    let style = TextStyle::new(13.5).align(TextAlign::Center);
    let wide = room.width() - 2.0 * PAD;
    let lines = layout(ui, text, &style, Some(wide));
    let ink = ui.surface.secondary();
    let at = vec2(room.min.x + PAD, room.center().y - lines.size.y / 2.0);
    ui.painter().text(vec2(at.x.round(), at.y.round()), &lines, ink);
    told_text(ui, "empty", room, text);
}

/// From where one begins to read, in the middle of the height.
fn write(ui: &mut Ui, sheet: &Sheet, room: Rect, text: &str, style: &TextStyle, ink: Color) {
    let text = layout(ui, text, style, Some(room.width().max(1.0)));
    let left = if sheet.is_mirrored { room.max.x - text.size.x } else { room.min.x };
    ui.painter().text(vec2(left.round(), (room.center().y - text.size.y / 2.0).round()), &text, ink);
}

fn center(ui: &mut Ui, room: Rect, text: &str, ink: Color) {
    let style = WORD.align(TextAlign::Center);
    let text = layout(ui, text, &style, Some(room.width() - 12.0));
    let at = vec2(room.min.x + 6.0, room.center().y - text.size.y / 2.0);
    ui.painter().text(vec2(at.x.round(), at.y.round()), &text, ink);
}

/// Where it lies, as people write it.
fn folder_of(item: &Item) -> String {
    let Some(folder) = item.path.parent() else { return String::new() };
    match folder.strip_prefix(home()) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => folder.display().to_string(),
    }
}
