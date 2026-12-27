//! The properties of a program: what the person can change about it.

use super::*;
use crate::launchers::{self, Launcher};

pub(super) struct Form {
    app: App,
    /// As it was when this opened, and as it is written now.
    before: Launcher,
    now: Launcher,
    /// Whether something was changed earlier, which can be taken back.
    is_changed: bool,
    /// The picture for the name that is typed, and others with such a name.
    picture: Option<PathBuf>,
    pictures: Vec<(String, PathBuf)>,
    /// Whether the keyboard goes to the first field.
    is_new: bool,
    /// The fields. Enter in one of them keeps everything.
    fields: Vec<Id>,
    /// Why it was not kept.
    error: String,
    /// The program that is not there.
    missing: String,
}

const HEAD: f32 = 48.0;
const FOOT: f32 = 46.0;
const NAME: f32 = 20.0;
const FIELD: f32 = 44.0;
const GAP: f32 = 10.0;
const GROUPS: [Group; 4] = [Group::Office, Group::Media, Group::Tools, Group::System];
/// How many pictures stand below the name.
const PICTURES: usize = 10;

impl Shell {
    pub(super) fn open_form(&mut self, app: &App) {
        let (id, language, app) = (app.id.clone(), self.language.clone(), app.clone());
        self.worker.ask(
            "form",
            move || launchers::read(&id, &language),
            |shell, read| {
                let Some((now, is_changed)) = read.filter(|_| shell.open == Some(View::Start)) else {
                    return;
                };
                shell.menu.form = Some(Form {
                    picture: app.icon.clone(),
                    app,
                    before: now.clone(),
                    now,
                    is_changed,
                    pictures: Vec::new(),
                    is_new: true,
                    fields: Vec::new(),
                    error: String::new(),
                    missing: String::new(),
                });
            },
        );
    }

    pub(super) fn fail_form(&mut self, error: &str) {
        if let Some(form) = &mut self.menu.form {
            form.error = error.to_string();
        }
    }

    pub(super) fn show_form(&mut self, ui: &mut Ui) {
        let Some(mut form) = self.menu.form.take() else { return };
        let area = ui.area();
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let back = self.turn(area, rect(area.min.x, area.min.y + 2.0, 40.0, 40.0));
        let r = spot(ui, "back", back, false);
        let arrow = if self.language.starts_right() { icons::ARROW_RIGHT } else { icons::ARROW_LEFT };
        ui.painter().icon(back.center(), 18.0, arrow, color);
        ui.describe(|| AccessNode::new(r.id, Role::Button, back, self.say(Word::Undo)));
        let is_left = r.clicked;
        let sign = self.turn(area, rect(area.min.x + 50.0, area.min.y + 6.0, 32.0, 32.0));
        if let Some(icon) = form.picture.as_deref().and_then(|path| picture(ui, path)) {
            ui.painter().image(sign, 0.0, icon);
        }
        let title = self.turn(area, rect(area.min.x + 94.0, area.min.y, area.width() - 94.0, 44.0));
        let bold = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, title, &form.app.name, bold, color);

        let is_typing = ui.ctx.focus().is_some_and(|focus| form.fields.contains(&focus));
        let entered = is_typing && ui.ctx.input.take_key(Key::Enter);

        let list = Rect::from_min_max(
            vec2(area.min.x, area.min.y + HEAD),
            vec2(area.max.x, area.max.y - FOOT - 6.0),
        );
        ui.at(Id::new("form"), list, |ui| {
            roll(ui, &Scroll::vertical(), list.height(), |ui| self.form_fields(ui, &mut form));
        });

        let foot = rect(area.min.x, area.max.y - 40.0, area.width(), 40.0);
        let can_save = form.now != form.before
            && !form.now.name.trim().is_empty()
            && !form.now.command.trim().is_empty();
        let word = self.say(Word::Save);
        let style = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        let wide = width_of(ui, word, &style, 200.0) + 44.0;
        let save = self.turn(foot, rect(foot.max.x - wide, foot.min.y, wide, foot.height()));
        let mut is_saved = false;
        ui.faded(if can_save { 1.0 } else { 0.45 }, |ui| {
            let r = spot(ui, "save", save, true);
            ui.painter().fill(save, 12.0, accent);
            write(ui, save, word, style, accent.contrasting(), 0.5);
            ui.focus_ring(r.id, save, 12.0);
            ui.describe(|| AccessNode::new(r.id, Role::Button, save, word));
            is_saved = can_save && (r.clicked || entered);
        });
        let rest = rect(foot.min.x, foot.min.y, foot.width() - wide - 12.0, foot.height());
        let mut is_set_back = false;
        if !form.error.is_empty() {
            let danger = ui.ctx.theme.danger;
            self.write(ui, self.turn(foot, rest), &form.error, TextStyle::new(12.5).max_lines(2), danger);
        } else if form.is_changed {
            let text = self.say(Word::SetBack);
            let wide = width_of(ui, text, &TextStyle::new(13.5), rest.width() - 60.0) + 58.0;
            let place = self.turn(foot, rect(rest.min.x, rest.min.y, wide, rest.height()));
            let r = spot(ui, "set back", place, false);
            self.line(ui, place, icons::UNDO, text, color);
            ui.describe(|| AccessNode::new(r.id, Role::Button, place, text));
            is_set_back = r.clicked;
        }
        if is_left {
            ui.ctx.request_repaint();
            return;
        }
        let id = form.app.id.clone();
        if is_set_back {
            self.change_launcher(move || launchers::set_back(&id));
        } else if is_saved {
            self.save_form(&form);
        }
        self.menu.form = Some(form);
    }

    fn form_fields(&self, ui: &mut Ui, form: &mut Form) {
        ui.spacing = 0.0;
        let all = ui.available_width();
        let wide = all - 14.0;
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let small = TextStyle::new(12.0).max_lines(1);
        let title = |ui: &mut Ui, word: Word| {
            let row = ui.allocate(vec2(all, NAME));
            let row = self.turn(row, rect(row.min.x + 4.0, row.min.y, wide - 8.0, NAME));
            self.write(ui, row, self.say(word), small, quiet);
        };
        // Its ring stands around it, and would be cut at the edge.
        let field = |ui: &mut Ui, word: Word, text: &mut String, error: String| {
            title(ui, word);
            let place = rect(ui.cursor().x + 3.0, ui.cursor().y + 2.0, wide - 6.0, FIELD + 26.0);
            let field = ui.at(Id::new(("field", word.english())), place, |ui| {
                ui.add(
                    TextField::new("", text)
                        .name(self.say(word))
                        .width(wide - 6.0)
                        .max_length(500)
                        .error(error),
                )
            });
            ui.allocate(vec2(all, field.rect.height() + GAP));
            field.inner
        };
        let name = field(ui, Word::AppName, &mut form.now.name, String::new());
        if std::mem::take(&mut form.is_new) {
            ui.ctx.set_focus(Some(name.id));
            ui.ctx.request_repaint();
        }
        let missing = match form.missing.as_str() {
            "" => String::new(),
            name => self.say(Word::NoProgram).replace("{}", name),
        };
        let command = field(ui, Word::AppCommand, &mut form.now.command, missing);
        if command.changed {
            form.missing.clear();
        }
        let icon = field(ui, Word::AppIcon, &mut form.now.icon, String::new());
        if icon.changed {
            self.look_for_pictures(&form.now.icon);
        }
        form.fields = vec![name.id, command.id, icon.id];
        if !form.pictures.is_empty() {
            let row = ui.allocate(vec2(all, 48.0));
            let step = (wide / PICTURES as f32).min(52.0);
            let fit = (wide / step) as usize;
            let mut chosen = None;
            for (index, (name, path)) in form.pictures.iter().enumerate().take(fit) {
                let place = rect(row.min.x + step * index as f32, row.min.y, step - 4.0, 44.0);
                let place = self.turn(rect(row.min.x, row.min.y, wide, 44.0), place);
                let r = spot(ui, ("picture", index), place, form.now.icon == *name);
                if let Some(icon) = picture(ui, path) {
                    ui.painter().image(Rect::from_center_size(place.center(), Vec2::splat(32.0)), 0.0, icon);
                }
                ui.describe(|| AccessNode::new(r.id, Role::Button, place, name.clone()));
                if r.clicked {
                    chosen = Some((name.clone(), path.clone()));
                }
            }
            if let Some((name, path)) = chosen {
                (form.now.icon, form.picture) = (name, Some(path));
            }
            ui.allocate(vec2(all, GAP - 4.0));
        }
        title(ui, Word::Category);
        let row = ui.allocate(vec2(all, 38.0));
        let choices: Vec<(String, bool)> = GROUPS
            .iter()
            .map(|group| (self.say(group.name()).to_string(), form.now.group == Some(*group)))
            .collect();
        if let Some(index) = self.one_of(ui, rect(row.min.x, row.min.y, wide, 36.0), "group", &choices) {
            form.now.group = Some(GROUPS[index]);
        }
        ui.allocate(vec2(all, GAP - 2.0));
        let row = ui.allocate(vec2(all, 40.0));
        let row = rect(row.min.x, row.min.y, wide, row.height());
        let r = spot(ui, "shown", row, false);
        let text = self.turn(row, rect(row.min.x + 8.0, row.min.y, wide - 70.0, row.height()));
        self.write(ui, text, self.say(Word::ShowApp), TextStyle::new(13.5).max_lines(1), color);
        let switch = self.turn(row, rect(row.max.x - 52.0, row.min.y + 8.0, 44.0, 24.0));
        self.show_switch(ui, r.id, switch, form.now.shown);
        let is_on = form.now.shown;
        ui.describe(|| AccessNode::new(r.id, Role::Switch, row, self.say(Word::ShowApp)).selected(is_on));
        if r.clicked {
            form.now.shown = !is_on;
        }
    }

    /// Finds the picture with this name, and some that are called like it.
    fn look_for_pictures(&self, name: &str) {
        let name = name.trim().to_string();
        let ask = move || (apps::icon_named(&name), launchers::pictures_like(&name, PICTURES));
        self.worker.ask("pictures", ask, |shell, (picture, pictures)| {
            if let Some(form) = &mut shell.menu.form {
                form.picture = picture.or_else(|| form.app.icon.clone());
                form.pictures = pictures;
            }
        });
    }

    fn save_form(&mut self, form: &Form) {
        let (id, now, language) = (form.app.id.clone(), form.now.clone(), self.language.clone());
        let command = (form.now.command != form.before.command).then(|| form.now.command.clone());
        // The fields for files are not there while nothing is opened.
        let missing = move || {
            let first = apps::split(&command?, None).into_iter().next().unwrap_or_default();
            (!apps::is_there(&first)).then_some(first)
        };
        self.worker.ask("launcher", missing, move |shell, missing| match missing {
            Some(name) => {
                if let Some(form) = &mut shell.menu.form {
                    form.missing = if name.is_empty() { "?".to_string() } else { name };
                }
            }
            None => shell.change_launcher(move || launchers::change(&id, &now, &language)),
        });
    }
}
