//! A look at a file without opening it: a picture, the beginning of a text, or what is in a folder.

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Icon as Sign, Rect, TextStyle, Ui, rect, vec2};
use plumora_look::files::{FOLDER, of_file};
use plumora_look::{Desktop, Icon, Seen, ground, layout, rolls, show_icon, told_text};

use crate::entry::Entry;
use crate::ground::frame;
use crate::lay::Lay;
use crate::over::{Dialog, Inside, Preview};
use crate::show::time_text;
use crate::small::{sign, size_text, write};
use crate::state::Files;

const ROW: f32 = 28.0;

impl Files {
    pub(super) fn preview(&mut self, ui: &mut Ui, whole: Lay, mut it: Preview, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        let size = (whole.wide() * 0.86, whole.area.height() * 0.9);
        let inner = frame(ui, whole, size, "");
        let head = whole.with(rect(
            inner.area.min.x,
            inner.area.min.y - crate::ground::TITLE,
            inner.wide(),
            crate::ground::TITLE,
        ));
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let facts = facts_of(&it.entry, desktop);
        let close = Rect::from_center_size(head.at_end(-6.0, 26.0).center(), vec2(32.0, 32.0));
        let mut is_over = sign(ui, close, Sign::Close, words.say("Close"), (false, true)).clicked;
        let (style, room) = (TextStyle::new(16.0), head.wide() - 44.0);
        write(ui, head.below(6.0).top(26.0), (0.0, room), &it.entry.title, &style, ink);
        write(ui, head.below(29.0).top(18.0), (0.0, room), &facts, &TextStyle::new(12.5), quiet);
        told_text(ui, "preview", head.area, &format!("{}, {facts}", it.entry.title));

        let input = &mut ui.ctx.input;
        is_over |= [Key::Space, Key::Escape].map(|key| input.take_key(key)).contains(&true);
        let opens = input.take_key(Key::Enter);
        let (left, right) = (input.take_key(Key::Left), input.take_key(Key::Right));
        let (back, next) = if whole.is_mirrored { (right, left) } else { (left, right) };
        let step = i32::from(next || input.take_key(Key::Down)) - i32::from(back || input.take_key(Key::Up));

        let room = rect(inner.area.min.x, inner.area.min.y, inner.wide(), inner.area.height() - 20.0);
        self.show_inside(ui, inner.with(room), &mut it, desktop);
        if opens {
            self.open_entry(&it.entry, desktop);
            return None;
        }
        if step != 0 {
            let pane = self.pane();
            let at = pane.at(&it.entry.key).map(|at| at as i32 + step).and_then(|at| usize::try_from(at).ok());
            if let Some(next) = at.and_then(|at| pane.list.get(at)).cloned() {
                pane.chosen.only(&next.key);
                pane.shows = Some(next.key.clone());
                ui.ctx.request_repaint();
                return Some(Dialog::Preview(Preview::new(next, &self.bell, self.view.shows_hidden)));
            }
        }
        (!is_over).then_some(Dialog::Preview(it))
    }

    /// What is in it, as far as it has been read.
    pub(crate) fn show_inside(&mut self, ui: &mut Ui, room: Lay, it: &mut Preview, desktop: &Desktop) {
        let words = &desktop.words;
        let (mut has_seen, mut is_read) = (false, true);
        if it.is_picture {
            let seen = self.photos.show(ui, room.area, 8.0, (&it.entry.path, it.entry.time));
            has_seen = seen != Seen::Nothing;
            told_text(ui, "picture", room.area, &it.entry.title);
        }
        match it.inside.look() {
            Some(Inside::Text(text)) => {
                ground(ui, room.area);
                let id = ui.name(("text", &it.entry.path));
                let (area, scroll) = rolls(room.area.shrink(12.0), 12.0);
                ui.at(id, area, |ui| {
                    ui.spacing = 0.0;
                    scroll.id("text").show(ui, |ui| {
                        // All letters are equally wide, as in programs for it.
                        let style = TextStyle::new(13.0).monospace();
                        let wide = ui.available_width();
                        for (at, line) in text.lines().enumerate() {
                            let line = layout(ui, if line.is_empty() { " " } else { line }, &style, Some(wide));
                            let place = ui.allocate(vec2(wide, line.size.y));
                            if place.intersects(ui.clip()) {
                                let ink = ui.surface.text();
                                ui.painter().text(place.min, &line, ink);
                                told_text(ui, ("line", at), place, line.text());
                            }
                        }
                    });
                });
                has_seen = true;
            }
            Some(Inside::Folder(all)) => {
                ground(ui, room.area);
                let id = ui.name(("folder", &it.entry.path));
                let (area, scroll) = rolls(room.area.shrink(10.0), 10.0);
                ui.at(id, area, |ui| {
                    ui.spacing = 0.0;
                    scroll.id("folder").show_rows(ui, ROW, all.len(), |ui, seen| {
                        for entry in &all[seen] {
                            let row = Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), room.is_mirrored);
                            let drawing = if entry.is_folder { FOLDER } else { of_file(entry.name.as_ref()) };
                            let icon = Rect::from_center_size(row.part(6.0, 28.0).center(), vec2(20.0, 20.0));
                            show_icon(ui, icon, &Icon::Drawing(drawing));
                            let ink = ui.surface.text();
                            let used = (38.0, row.wide() - 48.0);
                            write(ui, row, used, &entry.title, &TextStyle::new(13.5), ink);
                            told_text(ui, &entry.key, row.area, &entry.title);
                        }
                    });
                });
                if all.is_empty() {
                    nothing(ui, room, words.say("This folder is empty"));
                }
                has_seen = true;
            }
            Some(Inside::Nothing) => {}
            None => is_read = false,
        }
        if !has_seen {
            let icon = Rect::from_center_size(room.area.center() - vec2(0.0, 30.0), vec2(96.0, 96.0));
            let drawing = if it.entry.is_folder { FOLDER } else { of_file(it.entry.name.as_ref()) };
            show_icon(ui, icon, &Icon::Drawing(drawing));
            if is_read {
                let below = room.below(0.5 * room.area.height() + 20.0);
                nothing(ui, below, words.say("There is nothing to show of this file"));
            }
        }
    }
}

/// How large it is, and its last change.
pub fn facts_of(entry: &Entry, desktop: &Desktop) -> String {
    let size = if entry.is_folder { String::new() } else { size_text(entry.size) };
    let time = entry.time.map(|time| time_text(time, desktop)).unwrap_or_default();
    [size, time].into_iter().filter(|fact| !fact.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// A few words in the middle, where there is nothing else.
pub fn nothing(ui: &mut Ui, room: Lay, text: &str) {
    let wide = (room.wide() - 16.0).max(40.0);
    let line = layout(ui, text, &TextStyle::new(14.0).align(TextAlign::Center), Some(wide));
    let at = vec2(room.area.center().x - 0.5 * wide, room.area.center().y - 0.5 * line.size.y);
    let ink = ui.surface.secondary();
    ui.painter().text(at, &line, ink);
    told_text(ui, "nothing", room.area, text);
}
