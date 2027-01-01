//! Draws the parts of the window, one below the other.

use alovira::{Button, Rect, TextField, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::words::to_say;
use plumora_look::{
    Buttons, Desktop, Icon, around, button, layout, rolls, show_icon, told_choice, told_heading, told_text,
};

use crate::list::{One, What};

pub const PAD: f32 = 22.0;
pub const TOP: f32 = 20.0;
pub const GAP: f32 = 12.0;
pub const FOOT: f32 = 74.0;
pub const FIELD: f32 = 36.0;
pub const LABEL: f32 = 20.0;
pub const ROW: f32 = 40.0;
pub const SMALL: f32 = 26.0;
/// Of the icon that somebody can change.
pub const LARGE: f32 = 68.0;
/// Of the icons to choose from.
pub const CELL: f32 = 72.0;

pub const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(2);
pub const LINE: TextStyle = TextStyle::new(14.0).max_lines(1);
pub const STRONG: TextStyle = TextStyle::new(13.0).weight(Weight::Medium).max_lines(1);
pub const NOTE: TextStyle = TextStyle::new(12.5).max_lines(2);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Looks {
    Plain,
    Search,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum End {
    Yes,
    No,
}

/// What is drawn from top to bottom.
pub struct Sheet<'a, 'b> {
    pub ui: &'a mut Ui<'b>,
    pub desktop: &'a Desktop,
    pub whole: Rect,
    /// How far it is drawn.
    pub y: f32,
    /// A list ends here.
    pub end: f32,
}

impl Sheet<'_, '_> {
    /// All that follows is drawn below it.
    pub fn line(&mut self, high: f32) -> Rect {
        let line = rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, high);
        self.y += high + GAP;
        line
    }

    pub fn text(&mut self, line: Rect, text: &str, style: &TextStyle, is_strong: bool) -> f32 {
        let laid = layout(self.ui, text, style, Some(line.width()));
        let left = if self.desktop.words.is_from_right() { line.max.x - laid.size.x } else { line.min.x };
        let ink = if is_strong { self.ui.surface.text() } else { self.ui.surface.secondary() };
        self.ui.painter().text(vec2(left, line.min.y), &laid, ink);
        laid.size.y
    }

    pub fn title(&mut self, title: &str) {
        let (left, right) = Buttons::of(&self.desktop.settings, &self.desktop.words).room();
        let from = self.whole.min.x + PAD.max(left + GAP);
        let line = rect(from, self.y, self.whole.max.x - PAD.max(right + GAP) - from, 44.0);
        told_heading(self.ui, "title", line, title);
        self.y += (self.text(line, title, &TITLE, true) + GAP).max(44.0);
    }

    /// Beside the buttons, which leave this much room.
    pub fn note(&mut self, note: &'static str, is_wrong: bool, room: f32) {
        let (note, style) = (self.desktop.words.say(note), &NOTE);
        let left =
            if self.desktop.words.is_from_right() { self.whole.max.x - PAD - room } else { self.whole.min.x + PAD };
        let high = layout(self.ui, note, style, Some(room)).size.y;
        let line = rect(left, self.whole.max.y - PAD - 0.5 * (FIELD + high), room, high);
        told_text(self.ui, "note", line, note);
        self.text(line, note, style, is_wrong);
    }

    /// Says whether something else stands in it now.
    pub fn field(
        &mut self,
        (left, wide): (f32, f32),
        (id, looks): (&str, Looks),
        (label, example): (Option<&'static str>, &'static str),
        text: &mut String,
        longest: usize,
        is_first: bool,
    ) -> bool {
        let words = &self.desktop.words;
        let example = words.say(example);
        let name = label.map_or(example, |label| words.say(label));
        if label.is_some() {
            self.text(rect(left, self.y, wide, LABEL), name, &STRONG, false);
            self.y += LABEL;
        }
        let line = rect(left, self.y, wide, FIELD);
        self.y += FIELD + GAP;
        around(self.ui, line);
        let (id, before) = (self.ui.name(id), text.clone());
        let field = TextField::new(example, text).name(name).width(wide).max_length(longest);
        let field = if looks == Looks::Search { field.search() } else { field };
        let response = self.ui.at(id, line, |ui| ui.add(field));
        if is_first {
            self.ui.ctx.set_focus(Some(response.inner.id));
        }
        *text != before
    }

    /// Says whether somebody wants another one.
    pub fn large_icon(&mut self, place: Rect, icon: &Icon, can_choose: bool) -> bool {
        let fill = self.ui.surface.fill().fade(0.75);
        self.ui.painter().fill(place, 16.0, fill);
        let response = can_choose.then(|| button(self.ui, "icon", place, false));
        show_icon(self.ui, Rect::from_center_size(place.center(), vec2(48.0, 48.0)), icon);
        let Some(response) = response else { return false };
        let sign = Rect::from_center_size(place.max - vec2(11.0, 11.0), vec2(20.0, 20.0));
        let accent = self.ui.ctx.theme.accent;
        self.ui.painter().fill(sign, 10.0, accent);
        self.ui.painter().icon(sign.center(), 12.0, alovira::Icon::Pencil, alovira::Color::WHITE);
        plumora_look::told(self.ui, &response, place, self.desktop.words.say("Choose an icon"));
        response.clicked
    }

    /// The room that is left above the buttons.
    pub fn rest(&self) -> Rect {
        rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, (self.end - self.y).max(ROW))
    }

    /// Says which one was pressed.
    pub fn rows(&mut self, all: &[One], chosen: Option<usize>) -> Option<usize> {
        let place = self.rest();
        if all.is_empty() {
            let nothing = self.desktop.words.say(to_say("Nothing found"));
            let laid = layout(self.ui, nothing, &LINE, Some(place.width()));
            told_text(self.ui, "nothing", place, nothing);
            let quiet = self.ui.surface.secondary();
            self.ui.painter().text(place.center() - laid.size * 0.5, &laid, quiet);
            return None;
        }
        let (is_mirrored, mut pressed) = (self.desktop.words.is_from_right(), None);
        let (id, (area, scroll)) = (self.ui.name("rows"), rolls(place, 0.75 * PAD));
        self.ui.at(id, area, |ui| {
            ui.spacing = 0.0;
            scroll.show_rows(ui, ROW, all.len(), |ui, seen| {
                for at in seen {
                    if row(ui, at, &all[at], chosen == Some(at), is_mirrored) {
                        pressed = Some(at);
                    }
                }
            });
        });
        pressed
    }

    pub fn cells(&mut self, all: &[One], chosen: &str) -> Option<usize> {
        let place = self.rest();
        let in_line = ((place.width() / CELL) as usize).max(1);
        let wide = place.width() / in_line as f32;
        let mut pressed = None;
        let (id, (area, scroll)) = (self.ui.name("cells"), rolls(place, 0.75 * PAD));
        self.ui.at(id, area, |ui| {
            ui.spacing = 0.0;
            scroll.show_rows(ui, CELL, all.len().div_ceil(in_line), |ui, seen| {
                for line in seen {
                    let whole = ui.allocate(vec2(ui.available_width(), CELL));
                    for (number, one) in all.iter().enumerate().skip(line * in_line).take(in_line) {
                        let left = whole.min.x + (number - line * in_line) as f32 * wide;
                        let cell = rect(left, whole.min.y, wide, CELL).shrink(3.0);
                        let is = matches!(&one.what, What::Icon(name) if name == chosen);
                        if is {
                            let accent = ui.ctx.theme.accent.fade(0.2);
                            ui.painter().fill(cell, 14.0, accent);
                        }
                        let response = button(ui, ("cell", number), cell, false);
                        show_icon(ui, Rect::from_center_size(cell.center(), vec2(44.0, 44.0)), &one.icon);
                        told_choice(ui, &response, cell, &one.title, is);
                        if response.clicked {
                            pressed = Some(number);
                        }
                    }
                }
            });
        });
        pressed
    }

    /// The buttons. `yes` can only be pressed when nothing is missing.
    pub fn foot(
        &mut self,
        yes: Option<&'static str>,
        no: &'static str,
        note: Option<(&'static str, bool)>,
    ) -> Option<End> {
        let (is_mirrored, mut from, mut end) = (self.desktop.words.is_from_right(), PAD, None);
        for (is, name) in [(End::Yes, yes), (End::No, Some(no))] {
            let Some(name) = name.map(|name| self.desktop.words.say(name)) else { continue };
            let most = 0.5 * (self.whole.width() - 2.0 * PAD - 10.0);
            let wide = (layout(self.ui, name, &LINE, None).size.x + 36.0).clamp(96.0, most);
            let left = if is_mirrored { self.whole.min.x + from } else { self.whole.max.x - from - wide };
            from += wide + 10.0;
            let place = rect(left, self.whole.max.y - PAD - FIELD, wide, FIELD);
            let (id, button) = (self.ui.name(("button", is == End::Yes)), Button::new(name).width(wide));
            let button = if is == End::Yes { button.prominent() } else { button };
            if is == End::No {
                around(self.ui, place);
            }
            let is_on = is == End::No || note.is_none_or(|(_, is_wrong)| is_wrong);
            if self.ui.at(id, place, |ui| ui.enabled(is_on, |ui| ui.add(button))).inner.clicked {
                end = Some(is);
            }
        }
        if let Some((note, is_wrong)) = note {
            self.note(note, is_wrong, self.whole.width() - PAD - from);
        }
        end
    }
}

fn row(ui: &mut Ui, at: usize, one: &One, is: bool, is_mirrored: bool) -> bool {
    let place = ui.allocate(vec2(ui.available_width(), ROW)).expand2(vec2(0.0, -1.0));
    if is {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place, 10.0, color);
    }
    let response = button(ui, ("row", at), place, false);
    let middle = if is_mirrored { place.max.x - 24.0 } else { place.min.x + 24.0 };
    show_icon(ui, Rect::from_center_size(vec2(middle, place.center().y), vec2(SMALL, SMALL)), &one.icon);
    let goes_in = matches!(one.what, What::Path(_, true));
    let text = layout(ui, &one.title, &LINE, Some(place.width() - 48.0 - if goes_in { 36.0 } else { 12.0 }));
    let left = if is_mirrored { place.max.x - 48.0 - text.size.x } else { place.min.x + 48.0 };
    let ink = ui.surface.text();
    ui.painter().text(vec2(left, place.center().y - 0.5 * text.size.y), &text, ink);
    if goes_in {
        let (x, quiet) = (if is_mirrored { place.min.x + 18.0 } else { place.max.x - 18.0 }, ui.surface.secondary());
        let arrow = if is_mirrored { alovira::Icon::ChevronLeft } else { alovira::Icon::ChevronRight };
        ui.painter().icon(vec2(x, place.center().y), 15.0, arrow, quiet);
    }
    told_choice(ui, &response, place, &one.title, is);
    response.clicked
}
