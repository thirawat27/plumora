//! Gives many files other names at once, and shows before how they will be called.

use alovira::input::Key;
use alovira::{Icon, TextField, TextStyle, Ui, vec2};
use plumora_deeds::{Change, Wrong};
use plumora_look::{Desktop, around, ground, rolls, told_text};

use crate::ground::{choices, frame};
use crate::lay::Lay;
use crate::over::{Dialog, Renames};
use crate::small::write;
use crate::state::Files;

const ROW: f32 = 28.0;

impl Files {
    pub(super) fn renames(&mut self, ui: &mut Ui, whole: Lay, mut it: Renames, desktop: &Desktop) -> Option<Dialog> {
        let words = &desktop.words;
        let title = words.fill("Rename {count} files", &[("count", &it.names.len().to_string())]);
        let inner = frame(ui, whole, (620.0, 520.0), &title);
        let is_field = ui.ctx.focus().is_none_or(|focus| it.fields.contains(&focus));
        let enter = is_field && ui.ctx.input.take_key(Key::Enter);
        let escape = ui.ctx.input.take_key(Key::Escape);
        let is_new = it.fields.is_empty();
        it.fields.clear();
        let half = 0.5 * (inner.wide() - 12.0);
        let rows = [
            [(words.say("New name"), &mut it.pattern.form), (words.say("Number of the first"), &mut it.first)],
            [
                (words.say("Find in the name"), &mut it.pattern.find),
                (words.say("Put in its place"), &mut it.pattern.with),
            ],
        ];
        for (at, row) in rows.into_iter().enumerate() {
            let line = inner.below(at as f32 * 62.0).top(54.0);
            for (column, (name, text)) in row.into_iter().enumerate() {
                let from = column as f32 * (half + 12.0);
                let part = line.with(line.part(from, from + half));
                let quiet = ui.surface.secondary();
                write(ui, part.top(18.0), (4.0, half), name, &TextStyle::new(12.0), quiet);
                let place = part.below(18.0).top(36.0).area;
                around(ui, place);
                let id = ui.name(("field", at, column));
                let field = ui.at(id, place, |ui| ui.add(TextField::new(name, text).name(name).width(half)));
                it.fields.push(field.inner.id);
            }
        }
        if is_new {
            ui.ctx.set_focus(it.fields.first().copied());
        }
        let quiet = ui.surface.secondary();
        let hint = words.say("{name} stands for the old name, and {number} counts.");
        write(ui, inner.below(122.0).top(24.0), (4.0, inner.wide() - 8.0), hint, &TextStyle::new(12.0), quiet);
        let first = it.first.trim().parse::<u32>().ok();
        it.pattern.first = first.unwrap_or(1);
        let all = it.changes();
        let list = inner.below(152.0);
        let list = list.top(list.area.height() - crate::ground::LOW);
        ground(ui, list.area);
        let id = ui.name("changes");
        let (area, scroll) = rolls(list.area.shrink(10.0), 10.0);
        ui.at(id, area, |ui| {
            ui.spacing = 0.0;
            scroll.id("changes").show_rows(ui, ROW, all.len(), |ui, seen| {
                for change in &all[seen] {
                    let row = Lay::new(ui.allocate(vec2(ui.available_width(), ROW)), whole.is_mirrored);
                    show(ui, row, change, desktop);
                }
            });
        });
        let is_right = first.is_some() && all.iter().all(|change| change.wrong.is_none());
        let can = is_right && all.iter().any(|change| change.from != change.to);
        let clicked = choices(ui, inner, &[words.say("Cancel"), words.say("Rename")], can);
        if clicked == Some(1) || enter && can {
            let all = all.into_iter().filter(|change| change.from != change.to);
            self.names_changed(it.folder, all.map(|change| (change.from, change.to)).collect());
            return None;
        }
        (clicked.is_none() && !escape).then_some(Dialog::Renames(it))
    }
}

fn show(ui: &mut Ui, row: Lay, change: &Change, desktop: &Desktop) {
    let (style, half) = (TextStyle::new(13.0), 0.5 * row.wide());
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let old = plumora_files::title(&change.from);
    write(ui, row, (8.0, half - 28.0), &old, &style, quiet);
    let way = if row.is_mirrored { Icon::ArrowLeft } else { Icon::ArrowRight };
    ui.painter().icon(row.part(half - 14.0, half).center(), 12.0, way, quiet);
    let words = &desktop.words;
    let (text, ink) = match change.wrong {
        None => (plumora_files::title(&change.to), ink),
        Some(wrong) => {
            let text = match wrong {
                Wrong::NoName => words.say("No file can have this name"),
                Wrong::Twice => words.say("Two would have the same name"),
                Wrong::Taken => words.say("Something else has this name already"),
            };
            (text.to_string(), alovira::Color::hex(0xE5_48_4D))
        }
    };
    write(ui, row, (half + 10.0, half - 18.0), &text, &style, ink);
    told_text(ui, ("change", &change.from), row.area, &format!("{old}, {text}"));
}
