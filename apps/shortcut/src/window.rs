//! The window itself: what the shortcut opens, its name and its icon, and below them a list to choose from.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use alovira::input::Key;
use alovira::{Button, Rect, TextField, TextStyle, Ui, Weight, rect, vec2};
use plumora_base::complain;
use plumora_look::files::{FOLDER, of_file};
use plumora_look::programs::Role;
use plumora_look::surface::OwnWindow;
use plumora_look::words::to_say;
use plumora_look::{
    Buttons, Desktop, Icon, around, button, layout, one_of, rolls, show_icon, told_choice, told_heading, told_text,
};

use crate::form::{Form, Kind, path};
use crate::list::{One, What, files, icon, icons, programs};

const NAME: &str = "plumora-shortcut";
const SIZE: (u32, u32) = (480, 640);
const PAD: f32 = 22.0;
const TOP: f32 = 20.0;
const GAP: f32 = 12.0;
const FOOT: f32 = 74.0;
const FIELD: f32 = 36.0;
const LABEL: f32 = 20.0;
const ROW: f32 = 40.0;
const SMALL: f32 = 26.0;
/// Of the icon that somebody can change.
const LARGE: f32 = 68.0;
/// Of the icons to choose from.
const CELL: f32 = 72.0;
const LONGEST: usize = 2000;
const LONGEST_NAME: usize = 120;

const TITLE: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold).max_lines(2);
const LINE: TextStyle = TextStyle::new(14.0).max_lines(1);
const STRONG: TextStyle = TextStyle::new(13.0).weight(Weight::Medium).max_lines(1);
const NOTE: TextStyle = TextStyle::new(12.5).max_lines(2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Yes,
    No,
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;

pub struct Window {
    /// Where a new one comes.
    folder: PathBuf,
    /// The one that is changed, until the language is known in which it is read.
    wanted: Option<PathBuf>,
    form: Form,
    /// What is looked for among the icons, while one is chosen.
    seeks_icon: Option<String>,
    /// What the list shows, and for which words.
    list: (String, Vec<One>),
    /// Why it did not work.
    wrong: Option<&'static str>,
    is_ready: bool,
    is_done: bool,
}

impl Window {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            wanted: None,
            form: Form::default(),
            seeks_icon: None,
            list: Default::default(),
            wrong: None,
            is_ready: false,
            is_done: false,
        }
    }

    pub fn of(file: PathBuf) -> Self {
        let folder = file.parent().map(Path::to_path_buf).unwrap_or_default();
        Self { wanted: Some(file), ..Self::new(folder) }
    }

    fn title(&self) -> &'static str {
        if self.seeks_icon.is_some() {
            to_say("Choose an icon")
        } else if self.wanted.is_some() || self.form.old.is_some() {
            to_say("Change the shortcut")
        } else {
            to_say("New shortcut")
        }
    }

    /// Reads the one that is changed, once the language is known.
    fn begin(&mut self, desktop: &Desktop) {
        let Some(file) = self.wanted.take() else { return };
        let languages = desktop.words.language().names();
        let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
        match Form::of(file, &languages) {
            Some(form) => self.form = form,
            None => {
                complain!("{NAME}: this file is no shortcut");
                self.is_done = true;
            }
        }
    }

    fn finish(&mut self) {
        if self.form.lacks().is_some() {
            return;
        }
        match self.form.finish(&self.folder) {
            Ok(_) => self.is_done = true,
            Err(error) => {
                complain!("{NAME}: {error}");
                self.wrong = Some(match error.kind() {
                    ErrorKind::AlreadyExists => to_say("There is one like that already."),
                    ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                        to_say("Nothing can be written into this folder.")
                    }
                    ErrorKind::NotFound => to_say("It is not there any more."),
                    _ => to_say("It could not be saved."),
                });
            }
        }
    }

    fn icon(&self, desktop: &Desktop, pixels: u32) -> Icon {
        if self.form.kind != Kind::File {
            return icon(&self.form.icon, desktop, pixels);
        }
        let path = path(&self.form.to);
        Icon::Drawing(if path.is_dir() { FOLDER } else { of_file(&path) })
    }
}

impl plumora_look::Program for Window {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(self.title()).to_string();
        Some(OwnWindow { program: NAME, title, size: SIZE, least: (380, 460) })
    }

    fn is_done(&self) -> bool {
        self.is_done
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        self.begin(desktop);
        let whole = ui.area();
        let mut sheet = Sheet { ui, desktop, whole, y: whole.min.y + TOP };
        let title = self.title();
        sheet.title(desktop_say(sheet.desktop, title));
        let (enter, escape) = (sheet.ui.ctx.input.take_key(Key::Enter), sheet.ui.ctx.input.take_key(Key::Escape));
        if self.seeks_icon.is_some() {
            self.show_icons(&mut sheet);
            let is_over = sheet.foot(None, to_say("Back"), false).is_some();
            if is_over || escape {
                self.seeks_icon = None;
                sheet.ui.ctx.request_repaint();
            }
            return;
        }
        self.show_form(&mut sheet);
        let yes = if self.form.old.is_some() { to_say("Save") } else { to_say("Add") };
        let lacks = self.form.lacks();
        let end = sheet.foot(Some(yes), to_say("Cancel"), lacks.is_none());
        match end.or(escape.then_some(End::No)).or(enter.then_some(End::Yes)) {
            Some(End::Yes) => self.finish(),
            Some(End::No) => self.is_done = true,
            None => {}
        }
        self.is_ready = true;
    }
}

impl Window {
    fn show_form(&mut self, sheet: &mut Sheet) {
        let is_new = self.form.old.is_none();
        if is_new {
            let line = sheet.line(38.0);
            let names = [to_say("Program"), to_say("File or folder"), to_say("Web page")];
            let mut at = Kind::ALL.iter().position(|kind| *kind == self.form.kind).unwrap_or(0);
            let (id, words) = (sheet.ui.name("kinds"), &sheet.desktop.words);
            if sheet.ui.at(id, line, |ui| one_of(ui, words, "kind", &mut at, &names)).inner {
                self.form.turn(Kind::ALL[at]);
                if self.form.kind == Kind::Page {
                    let browser = sheet.desktop.programs.of_role(Role::Browser);
                    self.form.icon = browser.map(|it| it.icon.clone()).unwrap_or_default();
                }
                (self.wrong, self.is_ready) = (None, false);
            }
        }
        let goal = match self.form.kind {
            Kind::Program if is_new => to_say("Look for a program"),
            Kind::Program => to_say("Command"),
            Kind::File => to_say("Where it is"),
            Kind::Page => to_say("Address"),
        };
        if sheet.field("to", goal, &mut self.form.to, LONGEST, !self.is_ready && is_new) {
            (self.form.program, self.wrong) = (None, None);
            self.form.follow();
        }
        sheet.y += 2.0;
        let head = sheet.line(LARGE);
        let (is_mirrored, can_choose) = (sheet.desktop.words.is_from_right(), self.form.kind != Kind::File);
        let left = if is_mirrored { head.max.x - LARGE } else { head.min.x };
        let pixels = (48.0 * sheet.ui.ctx.pixels_per_point()).round() as u32;
        if sheet.large_icon(rect(left, head.min.y, LARGE, LARGE), &self.icon(sheet.desktop, pixels), can_choose) {
            self.seeks_icon = Some(String::new());
        }
        let beside = LARGE + 14.0;
        let from = if is_mirrored { head.min.x } else { head.min.x + beside };
        let after = sheet.y;
        sheet.y = head.min.y + 0.5 * (LARGE - LABEL - FIELD);
        let place = (from, head.width() - beside);
        if sheet.field_in(place, "name", to_say("Name"), &mut self.form.name, LONGEST_NAME, !self.is_ready && !is_new) {
            // An empty one follows again.
            (self.form.has_own_name, self.wrong) = (!self.form.name.is_empty(), None);
        }
        sheet.y = after;
        let lacks = self.form.lacks();
        if let Some(note) = self.wrong.or(lacks) {
            sheet.note(note, self.wrong.is_some());
        }
        match self.form.kind {
            Kind::Program if is_new => self.show_list(sheet, "program", programs),
            Kind::File => self.show_list(sheet, "file", |to, _, _| files(to, false)),
            _ => {}
        }
    }

    fn show_list(&mut self, sheet: &mut Sheet, kind: &str, find: impl FnOnce(&str, &Desktop, u32) -> Vec<One>) {
        let pixels = (SMALL * sheet.ui.ctx.pixels_per_point()).round() as u32;
        let key = format!("{kind} {pixels} {}", self.form.to);
        if self.list.0 != key {
            self.list = (key, find(&self.form.to, sheet.desktop, pixels));
        }
        let is_chosen = |one: &One| match &one.what {
            What::Program(program) => self.form.program.as_ref().is_some_and(|it| it.id == program.id),
            What::Path(whole, _) => *whole == self.form.to,
            What::Icon(_) => false,
        };
        let chosen = self.list.1.iter().position(is_chosen);
        let Some(at) = sheet.rows(&self.list.1, chosen) else { return };
        match self.list.1[at].what.clone() {
            What::Program(program) => self.form.choose(&program),
            What::Path(whole, _) => {
                self.form.to = whole;
                self.form.follow();
            }
            What::Icon(_) => {}
        }
        self.wrong = None;
        sheet.ui.ctx.request_repaint();
    }

    fn show_icons(&mut self, sheet: &mut Sheet) {
        let Some(mut sought) = self.seeks_icon.take() else { return };
        let is_first = !self.list.0.starts_with("icon ");
        sheet.field("icon", to_say("Look for an icon, or write where a picture is"), &mut sought, LONGEST, is_first);
        let pixels = (44.0 * sheet.ui.ctx.pixels_per_point()).round() as u32;
        let key = format!("icon {pixels} {sought}");
        if self.list.0 != key {
            self.list = (key, icons(&sought, sheet.desktop, pixels));
        }
        let is_path = sought.trim_start().starts_with(['/', '~']);
        let pressed = if is_path { sheet.rows(&self.list.1, None) } else { sheet.cells(&self.list.1, &self.form.icon) };
        match pressed.map(|at| self.list.1[at].what.clone()) {
            Some(What::Icon(name)) => {
                self.form.icon = name;
                self.list = Default::default();
                return sheet.ui.ctx.request_repaint();
            }
            Some(What::Path(whole, _)) => {
                sought = whole;
                sheet.ui.ctx.request_repaint();
            }
            _ => {}
        }
        self.seeks_icon = Some(sought);
    }
}

fn desktop_say<'a>(desktop: &'a Desktop, text: &'a str) -> &'a str {
    desktop.words.say(text)
}

struct Sheet<'a, 'b> {
    ui: &'a mut Ui<'b>,
    desktop: &'a Desktop,
    whole: Rect,
    /// How far it is drawn.
    y: f32,
}

impl Sheet<'_, '_> {
    /// All that follows is drawn below it.
    fn line(&mut self, high: f32) -> Rect {
        let line = rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, high);
        self.y += high + GAP;
        line
    }

    fn text(&mut self, line: Rect, text: &str, style: &TextStyle, is_strong: bool) -> f32 {
        let laid = layout(self.ui, text, style, Some(line.width()));
        let left = if self.desktop.words.is_from_right() { line.max.x - laid.size.x } else { line.min.x };
        let ink = if is_strong { self.ui.surface.text() } else { self.ui.surface.secondary() };
        self.ui.painter().text(vec2(left, line.min.y), &laid, ink);
        laid.size.y
    }

    fn title(&mut self, title: &str) {
        let (left, right) = Buttons::of(&self.desktop.settings, &self.desktop.words).room();
        let from = self.whole.min.x + PAD.max(left + GAP);
        let line = rect(from, self.y, self.whole.max.x - PAD.max(right + GAP) - from, 44.0);
        told_heading(self.ui, "title", line, title);
        self.y += (self.text(line, title, &TITLE, true) + GAP).max(44.0);
    }

    fn note(&mut self, note: &'static str, is_wrong: bool) {
        let note = self.desktop.words.say(note);
        let line = rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, 34.0);
        told_text(self.ui, "note", line, note);
        self.y += self.text(line, note, &NOTE, is_wrong) + GAP;
    }

    fn field(&mut self, id: &str, label: &'static str, text: &mut String, longest: usize, is_first: bool) -> bool {
        let place = (self.whole.min.x + PAD, self.whole.width() - 2.0 * PAD);
        self.field_in(place, id, label, text, longest, is_first)
    }

    /// Says whether something else stands in it now.
    fn field_in(
        &mut self,
        (left, wide): (f32, f32),
        id: &str,
        label: &'static str,
        text: &mut String,
        longest: usize,
        is_first: bool,
    ) -> bool {
        let label = self.desktop.words.say(label);
        self.text(rect(left, self.y, wide, LABEL), label, &STRONG, false);
        let line = rect(left, self.y + LABEL, wide, FIELD);
        self.y += LABEL + FIELD + GAP;
        around(self.ui, line);
        let (id, before) = (self.ui.name(id), text.clone());
        let field = TextField::new(label, text).width(wide).max_length(longest);
        let response = self.ui.at(id, line, |ui| ui.add(field));
        if is_first {
            self.ui.ctx.set_focus(Some(response.inner.id));
        }
        *text != before
    }

    /// Says whether somebody wants another one.
    fn large_icon(&mut self, place: Rect, icon: &Icon, can_choose: bool) -> bool {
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
    fn rest(&self) -> Rect {
        let foot = self.whole.max.y - FOOT;
        rect(self.whole.min.x + PAD, self.y, self.whole.width() - 2.0 * PAD, (foot - self.y).max(ROW))
    }

    /// Says which one was pressed.
    fn rows(&mut self, all: &[One], chosen: Option<usize>) -> Option<usize> {
        let place = self.rest();
        if all.is_empty() {
            self.note(to_say("Nothing found"), false);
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

    fn cells(&mut self, all: &[One], chosen: &str) -> Option<usize> {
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
    fn foot(&mut self, yes: Option<&'static str>, no: &'static str, can: bool) -> Option<End> {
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
            let is_on = can || is == End::No;
            if self.ui.at(id, place, |ui| ui.enabled(is_on, |ui| ui.add(button))).inner.clicked {
                end = Some(is);
            }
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
