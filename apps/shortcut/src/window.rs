//! The window itself: what the shortcut opens, a list to choose it from, its name and its icon.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use alovira::input::Key;
use alovira::{Ui, rect};
use plumora_base::complain;
use plumora_look::files::{FOLDER, of_file};
use plumora_look::programs::Role;
use plumora_look::surface::OwnWindow;
use plumora_look::words::to_say;
use plumora_look::{Desktop, Icon, one_of};

use crate::form::{Form, Kind, path};
use crate::list::{One, What, files, icon, icons, programs};
use crate::sheet::{End, FIELD, FOOT, GAP, LABEL, LARGE, Looks, PAD, SMALL, Sheet, TOP};

const NAME: &str = "plumora-shortcut";
const SIZE: (u32, u32) = (480, 640);
/// Without a list to choose from.
const SMALL_SIZE: (u32, u32) = (480, 400);
const LONGEST: usize = 2000;
const LONGEST_NAME: usize = 120;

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

    fn is_small(&self) -> bool {
        self.wanted.is_some() && !self.wanted.as_ref().is_some_and(|file| file.is_symlink())
    }

    /// With the first of the list, if nobody has chosen one.
    fn finish(&mut self) {
        let can_choose =
            self.form.kind == Kind::Program && !self.form.to.trim().is_empty() && self.form.lacks().is_some();
        if let Some(What::Program(program)) = self.list.1.first().filter(|_| can_choose).map(|one| &one.what) {
            return self.form.choose(&program.clone());
        }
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
        Icon::Drawing(if self.form.to.trim().is_empty() || path.is_dir() { FOLDER } else { of_file(&path) })
    }
}

impl plumora_look::Program for Window {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(self.title()).to_string();
        let size = if self.is_small() { SMALL_SIZE } else { SIZE };
        Some(OwnWindow { program: NAME, title, size, least: (400, 320) })
    }

    fn is_done(&self) -> bool {
        self.is_done
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        self.begin(desktop);
        let whole = ui.area();
        let mut sheet = Sheet { ui, desktop, whole, y: whole.min.y + TOP, end: whole.max.y - FOOT };
        let title = self.title();
        sheet.title(desktop_say(sheet.desktop, title));
        let (enter, escape) = (sheet.ui.ctx.input.take_key(Key::Enter), sheet.ui.ctx.input.take_key(Key::Escape));
        if self.seeks_icon.is_some() {
            self.show_icons(&mut sheet);
            let is_over = sheet.foot(None, to_say("Back"), None).is_some();
            if is_over || escape {
                self.seeks_icon = None;
                sheet.ui.ctx.request_repaint();
            }
            return;
        }
        self.show_form(&mut sheet);
        let yes = if self.form.old.is_some() { to_say("Save") } else { to_say("Add") };
        let wrong = self.wrong.map(|wrong| (wrong, true));
        let note = wrong.or_else(|| self.form.lacks().map(|lacks| (lacks, false)));
        let end = sheet.foot(Some(yes), to_say("Cancel"), note);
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
        let (kind, has_list) =
            (self.form.kind, self.form.kind == Kind::File || self.form.kind == Kind::Program && is_new);
        let (label, example, looks) = match kind {
            Kind::Program if is_new => (None, to_say("Look for a program"), Looks::Search),
            Kind::Program => (Some(to_say("Command")), "", Looks::Plain),
            Kind::File => (None, to_say("Write a name, or where it is"), Looks::Plain),
            Kind::Page => (Some(to_say("Address")), "example.com", Looks::Plain),
        };
        let place = (sheet.whole.min.x + PAD, sheet.whole.width() - 2.0 * PAD);
        let is_first = !self.is_ready && is_new;
        if sheet.field(place, ("to", looks), (label, example), &mut self.form.to, LONGEST, is_first) {
            (self.form.program, self.wrong) = (None, None);
            self.form.follow();
        }
        if has_list {
            // What comes out of it stands below the list.
            sheet.end = sheet.whole.max.y - FOOT - LARGE - GAP;
            match kind {
                Kind::File => self.show_list(sheet, "file", |to, _, _| files(to, false)),
                _ => self.show_list(sheet, "program", programs),
            }
            sheet.y = sheet.end + 0.5 * GAP;
        }
        self.show_result(sheet, !self.is_ready && !is_new);
    }

    /// The icon and the name that stand on the desktop then.
    fn show_result(&mut self, sheet: &mut Sheet, is_first: bool) {
        let head = sheet.line(LARGE);
        let (is_mirrored, can_choose) = (sheet.desktop.words.is_from_right(), self.form.kind != Kind::File);
        let left = if is_mirrored { head.max.x - LARGE } else { head.min.x };
        let pixels = (48.0 * sheet.ui.ctx.pixels_per_point()).round() as u32;
        if sheet.large_icon(rect(left, head.min.y, LARGE, LARGE), &self.icon(sheet.desktop, pixels), can_choose) {
            self.seeks_icon = Some(String::new());
        }
        let beside = LARGE + 14.0;
        let place = (if is_mirrored { head.min.x } else { head.min.x + beside }, head.width() - beside);
        let (after, name) = (sheet.y, (Some(to_say("Name")), ""));
        sheet.y = head.min.y + 0.5 * (LARGE - LABEL - FIELD);
        if sheet.field(place, ("name", Looks::Plain), name, &mut self.form.name, LONGEST_NAME, is_first) {
            // An empty one follows again.
            (self.form.has_own_name, self.wrong) = (!self.form.name.is_empty(), None);
        }
        sheet.y = after;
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
        let place = (sheet.whole.min.x + PAD, sheet.whole.width() - 2.0 * PAD);
        let example = to_say("Look for an icon, or write where a picture is");
        sheet.field(place, ("icon", Looks::Search), (None, example), &mut sought, LONGEST, is_first);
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
