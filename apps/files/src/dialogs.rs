//! What lies over the files and wants an answer first.

mod about;
mod asked;
mod commands;
pub mod preview;
mod renames;
mod with;

use std::path::PathBuf;

use alovira::Ui;
use alovira::input::Key;
use plumora_deeds::Deed;
use plumora_files::Trashed;
use plumora_look::{Desktop, Field};

use crate::drives;
use crate::ground::{BUTTON, choices, frame, grave, question, say};
use crate::lay::Lay;
use crate::notice::name_of;
use crate::over::{About, Dialog, Edited, Preview, Renames, With};
use crate::state::Files;
use crate::work::{Is, Task};

impl Files {
    pub fn dialogs(&mut self, ui: &mut Ui, whole: Lay, desktop: &mut Desktop) {
        if let Some(at) = self.works.all.iter().position(crate::work::Work::asks) {
            return self.asked(ui, whole, at, desktop);
        }
        let Some(dialog) = self.dialog.take() else { return };
        let id = ui.name("dialog");
        let kept = ui.at(id, whole.area, |ui| self.dialog(ui, whole, dialog, desktop)).inner;
        if kept.is_none() && self.dialog.is_none() {
            ui.ctx.set_focus(None);
            ui.ctx.request_repaint();
        }
        // Something else may have taken its place.
        self.dialog = self.dialog.take().or(kept);
    }

    /// What is still open of it.
    fn dialog(&mut self, ui: &mut Ui, whole: Lay, dialog: Dialog, desktop: &mut Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        match dialog {
            Dialog::Erase { trashed, paths, is_all } => {
                let count = trashed.len() + paths.len();
                let only = trashed.first().map(Trashed::file).or(paths.first().map(PathBuf::as_path));
                let name = match trashed.first() {
                    Some(what) if !what.from.as_os_str().is_empty() => name_of(&what.from),
                    _ => only.map(name_of).unwrap_or_default(),
                };
                let text = match (is_all, count) {
                    (true, _) => words.say("Everything in the trash is deleted for good.").to_string(),
                    (_, 1) => words.fill("“{name}” is deleted for good.", &[("name", &name)]),
                    _ => {
                        words.fill("{count} files and folders are deleted for good.", &[("count", &count.to_string())])
                    }
                };
                let text = format!("{text} {}", words.say("Nobody can bring it back."));
                let names = [words.say("Cancel"), words.say("Delete for good")];
                match grave(ui, whole, words.say("Delete for good"), &text, &names) {
                    None => return Some(Dialog::Erase { trashed, paths, is_all }),
                    Some(1) => {
                        if !trashed.is_empty() {
                            self.works.begin(Task::Erase(trashed), Is::New);
                        }
                        if !paths.is_empty() {
                            self.works.begin(Task::Remove(paths), Is::New);
                        }
                    }
                    Some(_) => {}
                }
                None
            }
            Dialog::Left(left) => {
                let first = left.job.items.first();
                let name = first.map(|item| name_of(&item.from)).unwrap_or_default();
                let count = left.job.items.len().saturating_sub(1).to_string();
                let into = first.map(|item| name_of(&item.into)).unwrap_or_default();
                let all = [("name", &*name), ("count", &*count), ("folder", &*into)];
                let text = if count == "0" {
                    words.fill("“{name}” was on its way to “{folder}”.", &all)
                } else {
                    words.fill("“{name}” and {count} more were on their way to “{folder}”.", &all)
                };
                let more = words.say("No original is lost. It can go on where it ended, or stay as it is.");
                let names = [words.say("Leave it"), words.say("Go on")];
                match question(ui, whole, words.say("Something was interrupted"), &format!("{text} {more}"), &names) {
                    None => return Some(Dialog::Left(left)),
                    Some(1) => self.works.begin(Task::Left(left), Is::New),
                    Some(_) => left.forget(),
                }
                None
            }
            Dialog::Connect(field) => self.connect(ui, whole, field, desktop),
            Dialog::Renames(renames) => self.renames(ui, whole, renames, desktop),
            Dialog::About(about) => self.about(ui, whole, about, desktop),
            Dialog::With(with) => self.with(ui, whole, with, desktop),
            Dialog::Preview(preview) => self.preview(ui, whole, preview, desktop),
            Dialog::Commands(edited) => self.edited(ui, whole, edited, desktop),
        }
    }

    fn connect(&mut self, ui: &mut Ui, whole: Lay, mut field: Field, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        let inner = frame(ui, whole, (460.0, 236.0), words.say("Connect to another computer"));
        let text =
            words.say("Type an address such as smb://computer/folder, sftp://computer or davs://computer/folder.");
        let used = say(ui, inner, text);
        let (enter, escape) = (ui.ctx.input.take_key(Key::Enter), ui.ctx.input.take_key(Key::Escape));
        let place = inner.below(used + 10.0).top(BUTTON);
        field.show(ui, place.area, words.say("Address"), whole.is_mirrored);
        let can = field.text().contains("://");
        let names = [words.say("Cancel"), words.say("Connect")];
        let clicked = choices(ui, inner, &names, can);
        if clicked == Some(1) || enter && can {
            let address = field.text().trim().to_string();
            self.notice = Some(crate::notice::Notice::new(words.say("Connects …")));
            self.drive(drives::Does::Connect(address));
            return None;
        }
        (clicked.is_none() && !escape).then_some(Dialog::Connect(field))
    }

    pub fn open_renames(&mut self) {
        self.dialog = Renames::of(self.seen()).map(Dialog::Renames);
    }

    pub fn open_commands(&mut self) {
        self.dialog = Some(Dialog::Commands(Edited::new(&self.commands)));
    }

    pub fn open_preview(&mut self) {
        let entry = self.seen().marked().cloned();
        self.dialog = entry.map(|entry| Dialog::Preview(Preview::new(entry, &self.bell, self.view.shows_hidden)));
    }

    pub fn open_about(&mut self, paths: Vec<PathBuf>, desktop: &Desktop) {
        if !paths.is_empty() {
            self.dialog = Some(Dialog::About(Box::new(About::new(paths, &self.bell, desktop))));
        }
    }

    pub fn open_with(&mut self, desktop: &Desktop) {
        let paths: Vec<PathBuf> =
            self.seen().taken().iter().filter(|entry| !entry.is_folder).map(|entry| entry.path.clone()).collect();
        if !paths.is_empty() {
            self.dialog = Some(Dialog::With(With::new(paths, desktop)));
        }
    }

    pub fn names_changed(&mut self, folder: PathBuf, all: Vec<(std::ffi::OsString, std::ffi::OsString)>) {
        self.works.begin(Task::Deed(Deed::Names { folder, all }), Is::New);
    }
}
