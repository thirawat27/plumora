//! The page of the settings with all extensions, and that of each one: what it may do, its own settings, what it
//! costs, and why it has ended.

use super::*;
use crate::extensions::manifest::{Kind, Setting};
use crate::shell::column::{Column, ROW, Sign};
use alovira::access::Role;

const NOTE: f32 = 60.0;
/// So many choices stand side by side; more of them get a line of their own for each three.
const BESIDE: usize = 4;

impl Shell {
    /// Opens the page of all, or that of one.
    pub fn show_extensions(&mut self) {
        self.show_settings(Page::Extensions);
        self.extras.page = None;
    }

    /// Goes back from the page of one to that of all. Whether it was not there already.
    pub(in crate::shell) fn leave_extra(&mut self) -> bool {
        self.keep_typed();
        self.extras.page.take().is_some()
    }

    /// Whoever types and goes away at once means it all the same.
    pub(super) fn keep_typed(&mut self) {
        if let Some((id, name, text, _)) = self.extras.typed.take() {
            self.set_extra(&id, &name, &Value::from(text.trim()));
        }
    }

    /// Something was typed into a field, and is told at this time.
    pub(super) fn note_typed(&mut self, id: &str, name: &str, text: String, due: Instant) {
        if self
            .extras
            .typed
            .as_ref()
            .is_some_and(|(of, known, ..)| (of.as_str(), known.as_str()) != (id, name))
        {
            self.keep_typed();
        }
        self.extras.typed = Some((id.to_string(), name.to_string(), text, Some(due)));
    }

    pub(in crate::shell) fn name_of_open_extra(&self) -> Option<String> {
        let id = self.extras.page.as_ref()?;
        Some(self.extra(id).map_or(id, |manifest| &manifest.name).clone())
    }

    pub(in crate::shell) fn extensions_page(&mut self, ui: &mut Ui) {
        let area = Rect::from_min_size(ui.cursor(), vec2(ui.available_width(), 10.0));
        let mut column = Column::new(area);
        self.ask_for_rooms();
        match self.extras.page.clone().filter(|id| self.extras.all.iter().any(|one| one.id == *id)) {
            Some(id) => self.one_extra(ui, &mut column, &id),
            None => self.all_extras(ui, &mut column),
        }
        column.end(ui);
        if self.extras.running.is_empty() {
            return;
        }
        // The costs come again and again while somebody looks.
        ui.ctx.request_repaint_after(Duration::from_secs(1));
    }

    /// Whether this computer can make closed rooms. It is asked once, when somebody looks.
    fn ask_for_rooms(&mut self) {
        if std::mem::replace(&mut self.extras.asked_for_rooms, true) {
            return;
        }
        let can = || {
            let answer = std::process::Command::new("undora").args(["contain", "--extensions"]).output();
            answer.is_ok_and(|answer| answer.status.success())
        };
        self.worker.ask("rooms", can, |shell, can| shell.extras.has_rooms = Some(can));
    }

    fn all_extras(&mut self, ui: &mut Ui, column: &mut Column) {
        let (quiet, danger) = (ui.surface.secondary(), ui.ctx.theme.danger);
        if let Some(trouble) = self.extras.trouble.clone() {
            column.text(self, ui, &trouble, danger);
        }
        if self.extras.has_rooms == Some(false) {
            column.text(self, ui, self.say(Word::NoRoomHere), danger);
        }
        self.ask_to_replace(ui, column);
        let all = self.extras.all.clone();
        if !all.is_empty() {
            column.card(ui, NOTE * all.len() as f32);
        }
        for one in &all {
            let row = column.row(ui, NOTE);
            let on = self.is_extra_on(&one.id);
            let (name, about) = match &one.manifest {
                Ok(manifest) => (manifest.name.clone(), manifest.text.clone()),
                Err(error) => (one.id.clone(), error.clone()),
            };
            // The switch stands beside the way to its page.
            let first = self.turn(row, rect(row.min.x, row.min.y, row.width() - 74.0, row.height()));
            let end = self.turn(row, rect(row.max.x - 72.0, row.min.y + 8.0, 68.0, row.height() - 16.0));
            let state = self.state_of_extra(one);
            let note = if state.is_empty() { about } else { state };
            if self.way_row(ui, first, ("extension", &one.id), &Sign::Extension(&one.id), (&name, &note, ""))
            {
                self.extras.page = Some(one.id.clone());
            }
            if one.manifest.is_err() {
                continue;
            }
            let r = spot(ui, ("on", &one.id), end, false);
            let switch = Rect::from_center_size(end.center(), vec2(44.0, 24.0));
            self.show_switch(ui, r.id, switch, on);
            told::tell(ui, (r.id, end), Role::Switch, &name, |node| node.toggled(on));
            if r.clicked {
                self.switch_extra(&one.id, !on);
            }
        }
        column.text(self, ui, self.say(Word::ExtensionsNote), quiet);
        column.card(ui, ROW * 2.0);
        let row = column.row(ui, ROW);
        if self.deed_row(ui, row, "from file", icons::PACKAGE, self.say(Word::FromFile)) {
            self.choose_extension(false);
        }
        let row = column.row(ui, ROW);
        if self.deed_row(ui, row, "from folder", icons::FOLDER, self.say(Word::FromFolder)) {
            self.choose_extension(true);
        }
    }

    /// The one that waits for a yes, and who has made it and the one that is there: both only say so.
    fn ask_to_replace(&mut self, ui: &mut Ui, column: &mut Column) {
        let Some((_, clash)) = self.extras.clash.clone() else { return };
        let color = ui.surface.text();
        let question = format!("{}: {}", self.say(Word::AnotherIsHere), clash.from());
        column.text(self, ui, &question, color);
        let new = &clash.new;
        let maker = if new.author.is_empty() { &new.link } else { &new.author };
        let about = [maker, &new.version].into_iter().filter(|text| !text.is_empty());
        let about = about.map(String::as_str).collect::<Vec<_>>().join("  ·  ");
        column.card(ui, NOTE + ROW * 2.0);
        let row = column.row(ui, NOTE);
        self.row_text(ui, row, &Sign::Icon(icons::PACKAGE), (&new.name, &about), 0.0);
        let own = ui.name("clash");
        told::passage_of(ui, own, row, &format!("{question}. {} {about}", new.name));
        let row = column.row(ui, ROW);
        let is_yes = self.deed_row(ui, row, "replace", icons::REFRESH, self.say(Word::ReplaceIt));
        let row = column.row(ui, ROW);
        if self.deed_row(ui, row, "keep", icons::SHIELD, self.say(Word::Keep)) {
            self.extras.clash = None;
        }
        if is_yes {
            self.replace_extra();
        }
        column.space(12.0);
    }

    /// Why it is off or does not work, if there is something to say.
    fn state_of_extra(&self, one: &Installed) -> String {
        let choice = self.extras.choices.get(&one.id).cloned().unwrap_or_default();
        if choice.on && !one.asks_for(&choice).is_empty() {
            return self.say(Word::WantsMore).to_string();
        }
        self.why_ended(&one.id)
    }

    /// One that asks for something shows its page first, where everything stands that it wants.
    pub(super) fn switch_extra(&mut self, id: &str, on: bool) {
        let Some(one) = self.extras.all.iter().find(|one| one.id == id) else { return };
        let choice = self.extras.choices.get(id).cloned().unwrap_or_default();
        if !on {
            self.turn_extra_off(id);
        } else if one.asks_for(&choice).is_empty() {
            self.turn_extra_on(id);
        } else {
            self.extras.page = Some(id.to_string());
        }
    }

    /// Its window would be behind this one.
    fn choose_extension(&mut self, is_folder: bool) {
        self.open = None;
        let word = if is_folder { Word::FromFolder } else { Word::FromFile };
        let title = format!("--title={}", self.say(word));
        let words = "file=$(zenity --file-selection \"$@\") && exec plumora extension install \"$file\"";
        let kind = if is_folder {
            "--directory"
        } else {
            "--file-filter=.zip .tar .tar.gz | *.zip *.tar *.tar.gz *.tgz"
        };
        run(&["sh", "-c", words, "sh", &title, kind]);
    }

    /// Where a folder is. Another program knows that, so its name stands there until the answer has come.
    fn place_of_folder(&self, folder: &str) -> String {
        let mut known = self.extras.folders.borrow_mut();
        if let Some(place) = known.get(folder) {
            return place.clone();
        }
        known.insert(folder.to_string(), folder.to_string());
        let name = folder.to_string();
        let find = {
            let name = name.clone();
            move || run::folder_of(&name)
        };
        self.worker.ask(&format!("folder {folder}"), find, move |shell, place| {
            if let Some(place) = place {
                shell.extras.folders.borrow_mut().insert(name, place.to_string_lossy().into_owned());
            }
        });
        folder.to_string()
    }

    pub(super) fn right_in_words(&self, right: &Right) -> (Icon, String) {
        let say = |word: Word| self.say(word).to_string();
        match right {
            Right::Network => (icons::GLOBE, say(Word::RightNetwork)),
            Right::Read(folder) => {
                (icons::FOLDER, format!("{}: {}", self.say(Word::RightRead), self.place_of_folder(folder)))
            }
            Right::Copy => (icons::COPY, say(Word::RightCopy)),
            Right::Programs => (icons::ROCKET, say(Word::RightPrograms)),
            Right::Messages => (icons::BELL, say(Word::RightMessages)),
            Right::Search => (icons::SEARCH, say(Word::RightSearch)),
            Right::Files => (icons::DOCUMENT, say(Word::RightFiles)),
            Right::Wake(seconds) => (icons::CLOCK, format!("{} ({seconds} s)", self.say(Word::RightWake))),
        }
    }

    fn one_extra(&mut self, ui: &mut Ui, column: &mut Column, id: &str) {
        let Some(one) = self.extras.all.iter().find(|one| one.id == id).cloned() else { return };
        let (color, quiet, danger) = (ui.surface.text(), ui.surface.secondary(), ui.ctx.theme.danger);
        let manifest = match &one.manifest {
            Ok(manifest) => manifest.clone(),
            Err(error) => {
                column.text(self, ui, error, danger);
                return self.offer_remove(ui, column, &one);
            }
        };
        let on = self.is_extra_on(id);
        let choice = self.extras.choices.get(id).cloned().unwrap_or_default();
        let asks = one.asks_for(&choice);

        let head = column.place(70.0);
        let face = self.turn(head, rect(head.min.x, head.min.y + 4.0, 56.0, 56.0));
        self.show_face(ui, id, face);
        let line = |top: f32, high: f32| {
            self.turn(head, rect(head.min.x + 72.0, head.min.y + top, head.width() - 72.0, high))
        };
        let bold = TextStyle::new(17.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, line(6.0, 26.0), &manifest.name, bold, color);
        let by = &manifest.author[..];
        let about = [by, &manifest.version].into_iter().filter(|text| !text.is_empty()).collect::<Vec<_>>();
        self.write(ui, line(34.0, 20.0), &about.join("  ·  "), TextStyle::new(12.5).max_lines(1), quiet);
        if !manifest.text.is_empty() {
            column.text(self, ui, &manifest.text, color);
        }
        let why = self.state_of_extra(&one);
        if !why.is_empty() {
            column.text(self, ui, &why, danger);
        }

        column.title(self, ui, self.say(Word::ItAsksFor));
        let rights = manifest.rights();
        column.card(ui, 44.0 * rights.len().max(1) as f32);
        if rights.is_empty() {
            let row = column.row(ui, 44.0);
            self.row_text(ui, row, &Sign::Icon(icons::SHIELD), (self.say(Word::AsksNothing), ""), 0.0);
        }
        for right in &rights {
            let row = column.row(ui, 44.0);
            let (icon, text) = self.right_in_words(right);
            self.row_text(ui, row, &Sign::Icon(icon), (&text, ""), 0.0);
        }

        column.space(12.0);
        let place = column.place(42.0);
        let is_question = !on || !asks.is_empty();
        let (r, ink) = tile(ui, "turn", place, is_question);
        let word = if is_question { Word::AllowAndTurnOn } else { Word::TurnOff };
        label(ui, place, self.say(word), TextStyle::new(14.0).weight(Weight::Bold).max_lines(1), ink, 0.5);
        named(ui, &r, self.say(word));
        if r.clicked {
            if is_question { self.turn_extra_on(id) } else { self.turn_extra_off(id) }
        }

        if on && let Some((memory, processor)) = self.extras.costs.get(id).copied() {
            column.title(self, ui, self.say(Word::Resources));
            column.card(ui, 44.0 * 2.0);
            let facts = [
                (Word::Memory, icons::MEMORY, format!("{:.1} MB", memory as f64 / 1_048_576.0)),
                (Word::Processor, icons::GAUGE, format!("{:.1} %", processor * 100.0)),
            ];
            for (word, icon, text) in facts {
                let row = column.row(ui, 44.0);
                self.row_text(ui, row, &Sign::Icon(icon), (self.say(word), ""), 120.0);
                let end = self.turn(row, rect(row.max.x - 126.0, row.min.y, 110.0, row.height()));
                self.state_of(ui, end, &text);
            }
        }
        if !manifest.settings.is_empty() {
            column.title(self, ui, self.say(Word::Settings));
            self.own_settings(ui, column, id, &manifest.settings);
        }
        if manifest.shows.desktop && on {
            column.card(ui, ROW);
            let row = column.row(ui, ROW);
            if self.deed_row(ui, row, "desktop", icons::PLUS, self.say(Word::ThingsPage)) {
                self.add_thing_by_name("extension", id);
                self.show_things_page(None);
            }
        }
        self.offer_remove(ui, column, &one);
    }

    fn offer_remove(&mut self, ui: &mut Ui, column: &mut Column, one: &Installed) {
        // Ours come and go with the package.
        if one.is_ours {
            return;
        }
        column.card(ui, ROW);
        let row = column.row(ui, ROW);
        if self.deed_row(ui, row, "remove", icons::TRASH, self.say(Word::Remove)) {
            self.extras.page = None;
            self.remove_extra(&one.id);
        }
    }

    fn own_settings(&mut self, ui: &mut Ui, column: &mut Column, id: &str, settings: &[Setting]) {
        let values = self.values_of(id);
        // Its height is that of a row, and more for many choices.
        let lines = |setting: &Setting| match &setting.kind {
            Kind::Choice(choices) if choices.len() > BESIDE => choices.len().div_ceil(3) as f32 * 40.0 + 40.0,
            _ => ROW,
        };
        column.card(ui, settings.iter().map(lines).sum());
        let mut changed: Option<(String, Value)> = None;
        for setting in settings {
            let now = values.get(&setting.name).unwrap_or(&setting.usual);
            let row = column.row(ui, lines(setting));
            let key = ("own", &setting.name);
            let mut set = |value: Value| changed = Some((setting.name.clone(), value));
            match &setting.kind {
                Kind::Switch => {
                    let on = *now == true;
                    if self.switch_row(ui, row, key, &Sign::None, (&setting.label, &setting.note, on)) {
                        set(Value::from(!on));
                    }
                }
                Kind::Choice(choices) if choices.len() > BESIDE => {
                    let name = rect(row.min.x, row.min.y, row.width(), 40.0);
                    self.row_text(ui, name, &Sign::None, (&setting.label, ""), 0.0);
                    for (line, part) in choices.chunks(3).enumerate() {
                        let place =
                            rect(row.min.x + 14.0, name.max.y + 40.0 * line as f32, row.width() - 28.0, 32.0);
                        let words: Vec<_> =
                            part.iter().map(|(value, label)| (label.clone(), now == value)).collect();
                        if let Some(index) = self.one_of(ui, place, (key, line), &words) {
                            set(Value::from(part[index].0.clone()));
                        }
                    }
                }
                Kind::Choice(choices) => {
                    let words: Vec<_> =
                        choices.iter().map(|(value, label)| (label.clone(), now == value)).collect();
                    if let Some(index) = self.pick_row(ui, row, key, &setting.label, &words) {
                        set(Value::from(choices[index].0.clone()));
                    }
                }
                Kind::Number(least, most, step, unit) => {
                    let now = now.as_f64().unwrap_or(*least);
                    let end = self.name_of(ui, row, &setting.label);
                    let text = format!("{now} {unit}");
                    let sides = [(end.min.x, icons::MINUS, -step), (end.max.x - 32.0, icons::PLUS, *step)];
                    let middle = rect(end.min.x + 36.0, end.min.y, end.width() - 72.0, end.height());
                    let color = ui.surface.text();
                    write(ui, middle, text.trim(), TextStyle::new(13.5).max_lines(1), color, 0.5);
                    for (index, (left, icon, by)) in sides.into_iter().enumerate() {
                        let place = self.turn(end, rect(left, row.center().y - 16.0, 32.0, 32.0));
                        let r = spot(ui, (key, index), place, true);
                        ui.painter().icon(place.center(), 16.0, icon, color);
                        let name = format!("{} {}", setting.label, if by < 0.0 { "−" } else { "+" });
                        named(ui, &r, &name);
                        let next = (now + by).clamp(*least, *most);
                        if r.clicked && next != now {
                            set(Value::from(next));
                        }
                    }
                }
                Kind::Text(hint) => {
                    let now = now.as_str().unwrap_or_default();
                    // What is typed is told when the hand rests, and until then it stands here.
                    let typed =
                        self.extras.typed.take_if(|(own, name, ..)| own == id && *name == setting.name);
                    let (mut text, due) =
                        typed.map_or((now.to_string(), None), |(.., text, due)| (text, due));
                    let has_changed = self.field_row(ui, row, (key, id), &setting.label, hint, &mut text);
                    let due =
                        if has_changed { Some(Instant::now() + Duration::from_millis(900)) } else { due };
                    match due {
                        Some(due) if due <= Instant::now() => set(Value::from(text.trim())),
                        Some(due) => {
                            ui.ctx.request_repaint_after(due - Instant::now());
                            self.note_typed(id, &setting.name, text, due);
                        }
                        None => {}
                    }
                }
            }
        }
        if let Some((name, value)) = changed {
            self.set_extra(id, &name, &value);
        }
    }
}
