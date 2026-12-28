//! What the icons and the free desktop offer after a click with the other button, and the field in which an
//! icon gets another name.

use super::*;
use crate::shell::choices::Line;
use crate::shell::settings::{Act, Page};
use alovira::input::{Event, Key, Modifiers};

/// What the free desktop offers: everything, or more about one line of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::shell) enum List {
    All,
    Documents,
    Sort,
    Size,
}

/// An icon that gets another name.
#[derive(Clone)]
pub(in crate::shell) struct Naming {
    item: Item,
    /// What it was, and what it is in the field.
    old: String,
    new: String,
    /// The part before the end of the name is chosen at first. That takes a few frames.
    step: u8,
    problem: Option<Word>,
    pub at: Vec2,
}

#[cfg(test)]
impl Naming {
    pub fn type_in(&mut self, name: &str) {
        self.new = name.to_string();
    }
}

impl Naming {
    /// With room for what is wrong, which is a sentence.
    pub fn height(&self) -> f32 {
        FIELD.1 + if self.problem.is_some() { 46.0 } else { 0.0 }
    }
}

/// The size of the field with its edge.
pub(in crate::shell) const FIELD: (f32, f32) = (300.0, 40.0);

impl Shell {
    /// What can be done with an icon, or with all that are chosen if it is one of them.
    pub(super) fn offer_chosen(&mut self, item: &Item, at: Vec2) {
        if item.key == MORE {
            return self.open_item(item, at);
        }
        self.show_these(Choices::Item { item: item.clone(), at });
    }

    /// Shows what can be done with the one that the keys are for, or with the desktop.
    pub fn offer_icon(&mut self) {
        match self.selected().cloned() {
            Some(item) => self.offer_chosen(&item, self.middle_of_item(&item.key)),
            None => self.offer_desk(self.cell_place((0, 0)).center()),
        }
    }

    pub(super) fn offer_desk(&mut self, at: Vec2) {
        self.desk.asked_at = Some(at);
        self.worker.ask("templates", desk::templates, |shell, templates| {
            shell.desk.templates = templates;
            // The list is open already, and becomes longer.
            shell.moved |= matches!(shell.choices, Some(Choices::Desk { list: List::Documents, .. }));
        });
        self.show_these(Choices::Desk { list: List::All, at });
    }

    /// The lines for an icon, with those that need the clipboard.
    pub(in crate::shell) fn lines_of_item(&self, item: &Item) -> Vec<Line> {
        let cut = (icons::CUT, Word::Cut, Choice::Cut);
        let copy = (icons::COPY, Word::Copy, Choice::Copy);
        let chosen = self.chosen();
        if chosen.len() > 1 && self.is_chosen(&item.key) {
            let mut lines = vec![(icons::OPEN_OUTSIDE, Word::OpenIt, Choice::OpenIt)];
            if chosen.iter().any(Item::is_file) {
                lines.extend([cut, copy, (icons::TRASH, Word::ToTrash, Choice::ToTrash)]);
            }
            lines.extend(self.line_of_extensions(item));
            return lines;
        }
        let mut lines = super::super::choices::choices_of_item(item, crate::files::has_trash);
        let mut more = if item.is_file() { vec![cut, copy] } else { Vec::new() };
        if item.takes_files() && item.kind != Kind::Trash {
            more.push((icons::PASTE, Word::Paste, Choice::Paste));
        }
        // The name of a link to a program is in the program.
        if item.is_link && matches!(item.kind, Kind::Program(_) | Kind::Link(_)) {
            lines.retain(|(_, _, choice)| *choice != Choice::Rename);
        }
        let first = [Choice::Rename, Choice::ToTrash, Choice::Eject];
        let place = lines.iter().position(|(_, _, choice)| first.contains(choice)).unwrap_or(lines.len());
        lines.splice(place..place, more);
        lines.extend(self.line_of_extensions(item));
        lines
    }

    /// If extensions can do something with it, and with all that are chosen together with it.
    fn line_of_extensions(&self, item: &Item) -> Option<Line> {
        let files = self.files_with(item);
        let can = !files.is_empty() && !self.actions_for(&files).is_empty();
        can.then_some((icons::EXTENSION, Word::Extensions, Choice::Extensions))
    }

    /// The files that are meant when something is chosen for this one.
    fn files_with(&self, item: &Item) -> Vec<PathBuf> {
        if self.is_chosen(&item.key) {
            return self.chosen_files();
        }
        item.is_file().then(|| item.path.clone()).into_iter().collect()
    }

    pub(in crate::shell) fn lines_of_desk(&self, list: List) -> Vec<Line> {
        match list {
            List::All => {
                let has_folder = desk::folder().is_some();
                let all = [
                    (has_folder, (icons::FOLDER_PLUS, Word::NewFolder, Choice::NewFolder)),
                    (has_folder, (icons::DOCUMENT_PLUS, Word::NewDocument, Choice::Show(List::Documents))),
                    (has_folder, (icons::PASTE, Word::Paste, Choice::Paste)),
                    (self.can_undo(), (icons::UNDO, Word::Undo, Choice::Undo)),
                    (!self.desk.items.is_empty(), (icons::CHECKS, Word::SelectAll, Choice::SelectAll)),
                    (true, (icons::SORT, Word::SortBy, Choice::Show(List::Sort))),
                    (true, (icons::GRID, Word::DeskIcons, Choice::Show(List::Size))),
                    (true, (icons::GEAR, Word::DesktopPage, Choice::DeskSettings)),
                ];
                all.into_iter().filter(|(is_there, _)| *is_there).map(|(_, line)| line).collect()
            }
            List::Documents => {
                let empty = (icons::DOCUMENT, Word::EmptyDocument, Choice::Document(0));
                let copies = (1..=self.desk.templates.len())
                    .map(|index| (icons::DOCUMENT, Word::NewDocument, Choice::Document(index)));
                std::iter::once(empty).chain(copies).collect()
            }
            List::Sort => {
                let ways = [Word::SortName, Word::SortKind, Word::SortSize, Word::BarDate];
                let ways = ways.into_iter().enumerate();
                let mut lines: Vec<Line> =
                    ways.map(|(index, word)| (icons::SORT, word, Choice::Sort(index))).collect();
                lines.push((icons::PIN, Word::KeepSorted, Choice::KeepSorted));
                if !self.style.icons_sorted {
                    lines.push((icons::GRID, Word::LineUp, Choice::LineUp));
                }
                lines
            }
            List::Size => {
                let sizes = [Word::Small, Word::Medium, Word::Large].into_iter().enumerate();
                sizes.map(|(index, word)| (icons::GRID, word, Choice::Size(index + 1))).collect()
            }
        }
    }

    /// What stands above the lines.
    pub(in crate::shell) fn title_of_desk(&self, list: List) -> &'static str {
        self.say(match list {
            List::All => Word::DesktopPage,
            List::Documents => Word::NewDocument,
            List::Sort => Word::SortBy,
            List::Size => Word::DeskIcons,
        })
    }

    /// The name of a document of which a copy can be made.
    pub(in crate::shell) fn name_of_document(&self, index: usize) -> Option<String> {
        let path = self.desk.templates.get(index.checked_sub(1)?)?;
        Some(desk::shown_name(&path.with_extension("")))
    }

    /// Whether there is something for a line to do.
    pub(in crate::shell) fn is_possible(&self, choice: Choice) -> bool {
        choice != Choice::Paste || self.desk.can_paste
    }

    /// Whether a line stands for what is so already.
    pub(in crate::shell) fn is_on(&self, choice: Choice) -> bool {
        match choice {
            Choice::Sort(index) => self.style.icon_order == index,
            Choice::Size(index) => self.style.icons == index,
            Choice::KeepSorted => self.style.icons_sorted,
            _ => false,
        }
    }

    pub(in crate::shell) fn use_desk(&mut self, choice: Choice, at: Vec2) {
        match choice {
            Choice::Show(list) => self.show_these(Choices::Desk { list, at }),
            Choice::NewFolder => self.make_folder(),
            Choice::Document(index) => {
                let template = index.checked_sub(1).and_then(|index| self.desk.templates.get(index)).cloned();
                self.make_document(self.say(Word::NewDocument), template);
            }
            Choice::Paste => self.paste_files(None),
            Choice::Undo => self.undo_last(),
            Choice::SelectAll => {
                self.desk.was_used = false;
                self.choose_all();
            }
            Choice::Sort(index) if self.style.icon_order == index => {
                self.desk.cells.clear();
                self.place_icons();
            }
            Choice::Sort(index) => self.act(Act::IconOrder, index),
            Choice::KeepSorted => self.act(Act::IconsSorted, 0),
            Choice::LineUp => self.line_up_icons(),
            Choice::Size(index) => self.act(Act::Icons, index),
            Choice::DeskSettings => self.show_settings(Page::Desk),
            _ => {}
        }
    }

    pub(in crate::shell) fn use_item(&mut self, item: &Item, choice: Choice, at: Vec2) {
        let path = &item.path;
        if !self.is_chosen(&item.key) {
            self.choose_only(&item.key);
        }
        match choice {
            Choice::OpenIt => {
                let at = self.middle_of_item(&item.key);
                self.chosen().iter().for_each(|item| self.open_item(item, at));
            }
            Choice::OpenWith => desk::choose_program(path),
            Choice::Trust => {
                let path = path.clone();
                let languages = self.language.clone();
                let read = move || {
                    desk::trust(&path);
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    apps::from_file(&path, &text, &languages.keys())
                };
                self.worker.ask("trust", read, |shell, app| {
                    shell.read_icons();
                    if let Some(app) = app {
                        shell.begin(&app);
                    }
                });
            }
            Choice::Cut | Choice::Copy => self.copy_files(choice == Choice::Cut),
            Choice::Paste => self.paste_files(Some(path.clone())),
            Choice::Rename => self.begin_naming(item.clone()),
            Choice::ToTrash => self.throw_away(self.chosen_files()),
            Choice::EmptyTrash => desk::empty_trash(),
            Choice::Eject => _ = item.disk.as_ref().map(|disk| self.eject(disk)),
            Choice::Properties => desk::show_properties(path),
            Choice::Extensions => {
                let files = self.files_with(item);
                self.open_popup(Popup::Files(files), at);
            }
            _ => {}
        }
    }

    // ---- Another name

    pub fn rename_icon(&mut self) {
        if let Some(item) = self.selected().filter(|item| item.is_file()).cloned() {
            self.begin_naming(item);
        }
    }

    /// A file that was made here gets its name as soon as it stands there.
    pub(super) fn name_new_icon(&mut self) {
        let is_new = |item: &&Item| self.desk.is_named_next.as_ref() == Some(&item.path);
        let Some(item) = self.desk.items.iter().find(is_new).cloned() else { return };
        self.desk.is_named_next = None;
        self.choose_only(&item.key);
        if self.open.is_none() {
            self.begin_naming(item);
        }
    }

    fn begin_naming(&mut self, item: Item) {
        let index = self.desk.items.iter().position(|known| known.key == item.key);
        let Some(cell) = index.and_then(|index| *self.desk.places.get(index)?) else { return };
        if item.is_link && matches!(item.kind, Kind::Program(_) | Kind::Link(_)) {
            return;
        }
        let place = self.cell_place(cell);
        // Where the name stands now.
        let at = vec2(place.center().x, place.min.y + self.picture_size() + 8.0);
        let old = self.name_of_item(&item);
        let naming = Naming { item, new: old.clone(), old, step: 0, problem: None, at };
        self.show_these(Choices::Name(naming));
    }

    pub(in crate::shell) fn show_naming(&mut self, ui: &mut Ui) {
        let area = ui.area();
        let Some(Choices::Name(naming)) = &mut self.choices else { return };
        let held = ui.ctx.input.modifiers;
        // The end of the name stays as it is, if nobody wants to change that too.
        let is_inside =
            !naming.item.is_file() || matches!(naming.item.kind, Kind::Program(_) | Kind::Link(_));
        let is_whole = is_inside || naming.item.kind == Kind::Folder;
        let end = naming.old.len() - crate::files::end_of(naming.old.as_bytes(), is_whole);
        match naming.step {
            // What was typed is not chosen again, so that it can be repaired.
            1 if naming.problem.is_some() => ui.ctx.input.apply(&Event::Key(Key::End), 0.0),
            _ if naming.problem.is_some() => {}
            1 => ui.ctx.input.apply(&Event::Key(Key::Home), 0.0),
            2 => {
                let shift = Modifiers { shift: true, ..Modifiers::default() };
                ui.ctx.input.apply(&Event::Modifiers(shift), 0.0);
                ui.ctx.input.apply(&Event::Key(Key::End), 0.0);
                let letters = naming.old[naming.old.len() - end..].chars().count();
                (0..letters).for_each(|_| ui.ctx.input.apply(&Event::Key(Key::Left), 0.0));
            }
            _ => {}
        }
        let problem = naming.problem.map(|word| self.language.say(word));
        let name = self.language.say(Word::Rename);
        let mut field = TextField::new("", &mut naming.new).name(name).width(area.width());
        if let Some(problem) = problem {
            field = field.error(problem);
        }
        let field = ui.at(Id::new("name of an icon"), area, |ui| ui.add(field)).inner;
        ui.ctx.input.apply(&Event::Modifiers(held), 0.0);
        if naming.step < 3 {
            naming.step += 1;
            ui.ctx.set_focus(Some(field.id));
            ui.ctx.request_repaint();
        }
        if field.submitted(ui) {
            match self.new_name() {
                Err(problem) => {
                    if let Some(Choices::Name(naming)) = &mut self.choices {
                        // It opens again with room for the sentence, and with what was typed.
                        (naming.problem, naming.step) = (Some(problem), 0);
                        self.moved = true;
                    }
                }
                Ok(_) => {
                    self.open = None;
                    self.end_naming();
                }
            }
        }
    }

    /// The name in the field, or nothing if it is as it was.
    pub(in crate::shell) fn new_name(&self) -> Result<Option<(Item, String)>, Word> {
        let Some(Choices::Name(naming)) = &self.choices else { return Ok(None) };
        if naming.new == naming.old {
            return Ok(None);
        }
        let is_inside = matches!(naming.item.kind, Kind::Program(_) | Kind::Link(_));
        let is_empty = naming.new.trim().is_empty();
        let name = std::ffi::OsStr::new(&naming.new);
        if is_empty || (!is_inside && !crate::files::is_name(name)) {
            return Err(Word::BadName);
        }
        let key = desk::key_of(name);
        if !is_inside && self.desk.items.iter().any(|item| item.key == key) {
            return Err(Word::IsThere);
        }
        Ok(Some((naming.item.clone(), naming.new.clone())))
    }

    /// Takes over the name in the field, as after a click beside it.
    fn end_naming(&mut self) {
        let new = self.new_name();
        if !self.put_naming_away() {
            return;
        }
        if let Ok(Some((item, name))) = new {
            self.give_name(&item, name);
        }
    }

    /// The old name stays.
    pub fn leave_naming(&mut self) {
        self.put_naming_away();
    }

    /// Whether there was one.
    fn put_naming_away(&mut self) -> bool {
        let naming = self.choices.take_if(|choices| matches!(choices, Choices::Name(_)));
        let Some(Choices::Name(naming)) = naming else { return false };
        self.desk.named = Some(naming);
        true
    }

    /// Something else is open now, or nothing.
    pub(super) fn follow_naming(&mut self) {
        if self.open != Some(View::Choices) {
            self.end_naming();
        }
    }
}
