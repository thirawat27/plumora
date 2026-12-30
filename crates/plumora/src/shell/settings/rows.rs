//! How the rows of a page look, and what a click on them does.

use super::*;
use std::sync::LazyLock;

const ROW: f32 = 52.0;

const NOTE: f32 = 40.0;

pub(super) const GAP: f32 = 12.0;

impl Shell {
    pub(super) fn show_page(&mut self, ui: &mut Ui) {
        let cards = self.cards();
        let width = ui.available_width();
        let heights = |card: &Card| card.rows.iter().map(|row| row_height(row, width)).sum::<f32>();
        let all = |card: &Card| heights(card) + if card.note.is_some() { NOTE } else { 0.0 } + GAP;
        let area = ui.allocate(vec2(width, cards.iter().map(all).sum()));
        // The bar for scrolling stands beside them.
        let area = rect(area.min.x, area.min.y, area.width() - 10.0, area.height());
        let mut top = area.min.y;
        for (number, card) in cards.into_iter().enumerate() {
            let height = heights(&card);
            let ground = rect(area.min.x, top, area.width(), height);
            if !matches!(
                card.rows[..],
                [] | [Row::Looks
                    | Row::Logo
                    | Row::DatePreview
                    | Row::BarPreview
                    | Row::Forms(_)
                    | Row::Networks(_)]
            ) && !matches!(card.rows[..], [Row::Heading(_) | Row::FindKeys])
            {
                let color = ui.surface.fill().fade(0.5);
                ui.painter().fill(ground, 14.0, color);
            }
            for (index, row) in card.rows.into_iter().enumerate() {
                let place = rect(area.min.x, top, area.width(), row_height(&row, width));
                if index > 0 {
                    let line = ui.surface.separator();
                    ui.painter().line(
                        vec2(place.min.x + 16.0, top),
                        vec2(place.max.x - 16.0, top),
                        1.0,
                        line,
                    );
                }
                self.show_row(ui, place, (number, index), row);
                top = place.max.y;
            }
            if let Some(note) = card.note {
                let place = rect(area.min.x + 16.0, top + 2.0, area.width() - 32.0, NOTE - 2.0);
                let quiet = ui.surface.secondary();
                self.write(ui, place, self.say(note), TextStyle::new(12.0).max_lines(2), quiet);
                top += NOTE;
            }
            top += GAP;
        }
    }

    fn show_row(&mut self, ui: &mut Ui, place: Rect, number: (usize, usize), row: Row) {
        match row {
            Row::Looks => self.looks(ui, place),
            Row::Papers => self.papers(ui, place),
            Row::Colors(word, colors, now, act) => self.colors(ui, place, word, &colors, now, act),
            Row::Screens => self.show_screens(ui, place),
            Row::DatePreview => self.date_preview(ui, place),
            Row::BarPreview => self.bar_preview(ui, place),
            Row::More => self.more(ui, place),
            Row::Below(page) => self.below(ui, place, number, page),
            Row::Forms(act) => self.forms(ui, place, act),
            Row::Logo => self.logo(ui, place),
            Row::Switch(word, on, act) => {
                if self.switch(ui, place, word, on) {
                    self.act(act, 0);
                }
            }
            Row::Pick(word, choices, act) => {
                group(ui, place, self.say(word));
                let end = self.name_of(ui, place, self.say(word));
                if let Some(index) = self.one_of(ui, end, number, &choices) {
                    self.act(act, index);
                }
            }
            Row::Slide(word, value, text, act) => {
                if let Some(value) = self.show_slider(ui, place, number, (word, value, &text, act)) {
                    self.slide(act, value);
                }
            }
            Row::List(name, now, act) => self.show_way(ui, place, number, (&name, &now, act)),
            Row::Ask(word, now, act) => {
                let r = spot(ui, ("ask", number), place, false);
                let end = self.name_of(ui, place, self.say(word));
                self.state_and_arrow(ui, place, end, &now);
                if r.clicked {
                    self.act(act, 0);
                }
            }
            Row::Networks(_) => self.networks_on_page(ui, place),
            Row::Door(door) => self.door(ui, place, door),
            Row::Fact(name, fact) => {
                passage(ui, number, place);
                let end = self.name_of(ui, place, &name);
                self.state_of(ui, end, &fact);
            }
            Row::Keys(shortcut) => {
                passage(ui, number, place);
                let end = self.name_of(ui, place, self.say(shortcut.word));
                self.show_caps(ui, end, &shortcut.caps_now(&self.settings.mine.all));
            }
            Row::Level(word, part, text) => self.how_full(ui, place, word, part, &text),
            Row::Device(device) => self.show_battery_of(ui, place, &device),
            Row::PenTest => self.pen_test(ui, place),
            Row::Thunder(index) => self.show_thunder(ui, place, index),
            Row::WebCalendar(index) => self.show_web_calendar(ui, place, index),
            Row::NewCalendar => self.add_calendar(ui, place),
            Row::CalendarServer(field) => self.show_server_field(ui, place, field),
            Row::OwnServer => self.show_server(ui, place),
            Row::CalendarFolder => self.show_calendar_folder(ui, place),
            Row::Keep(seconds) => self.ask_to_keep(ui, place, number, seconds),
            Row::Sign(index, name, wanted) => {
                let sign = self.sign_of(place).shrink(3.0);
                self.show_sign_of(ui, sign, index);
                let rest = rect(place.min.x + 42.0, place.min.y, place.width() - 42.0, place.height());
                let end = self.name_of(ui, self.turn(place, rest), &name);
                let ways =
                    [(Word::Automatic, None), (Word::OnBar, Some(true)), (Word::BehindArrow, Some(false))];
                let choices = ways.map(|(word, way)| (self.name(word), way == wanted));
                if let Some(chosen) = self.one_of(ui, end, number, &choices) {
                    self.choose_sign(index, ways[chosen].1);
                    self.later(Act::TraySigns);
                }
            }
            Row::TitleBar => self.title_bar(ui, place),
            Row::Bars => self.show_bars(ui, place),
            Row::BarParts(parts) => self.show_bar_parts(ui, place, &parts),
            Row::SpaceName(index) => self.space_name_row(ui, place, index),
            Row::Heading(word) => {
                let quiet = ui.surface.secondary();
                let bold = TextStyle::new(12.5).weight(Weight::Bold).max_lines(1);
                let text = rect(place.min.x + 4.0, place.min.y + 4.0, place.width() - 8.0, 20.0);
                self.write(ui, text, self.say(word), bold, quiet);
            }
            Row::Way(drawing, word, act) => {
                let r = spot(ui, ("way", number), place, false);
                show_drawing(ui, self.sign_of(place), drawing);
                self.name_beside(ui, place, self.say(word));
                self.arrow(ui, place);
                if r.clicked {
                    self.act(act, 0);
                }
            }
            Row::Button(icon, word, act) => {
                let r = spot(ui, ("button", number), place, false);
                let accent = ui.ctx.theme.accent;
                let sign = self.sign_of(place).center();
                ui.painter().icon(vec2(sign.x, place.center().y), 18.0, icon, accent);
                self.name_beside(ui, place, self.say(word));
                if r.clicked {
                    self.act(act, 0);
                }
            }
            Row::FindKeys => self.find_keys(ui, place),
            Row::Shortcut(user, name, caps, new) => self.show_shortcut(ui, place, user, &name, &caps, new),
            Row::OneOfKeys(user, index, caps) => self.show_one_of_keys(ui, place, user, index, &caps),
            Row::KeysWere(user, caps) => self.show_keys_before(ui, place, user, &caps),
            Row::KeysBack => self.ask_keys_back(ui, place),
            Row::Recorder => self.show_recorder(ui, place),
            Row::CommandField => self.command_field(ui, place),
            Row::Drive(index) => {
                if let Some(device) = self.drives_here().get(index).cloned() {
                    self.show_drive(ui, place, &device);
                }
            }
            Row::Thing(thing) => self.show_starter(ui, place, number, &thing),
            Row::Sender(sender, rule) => self.show_sender(ui, place, number, &sender, rule),
            Row::Sound(part) => self.show_sound_row(ui, place, number, part),
        }
    }

    /// The way to a page below this one.
    fn below(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), page: Page) {
        let r = spot(ui, ("below", number), row, false);
        let mut all = SECTIONS.iter().flat_map(|(_, pages)| pages.iter());
        let Some((_, drawing, word)) = all.find(|(known, ..)| *known == page) else { return };
        show_drawing(ui, self.sign_of(row), drawing);
        let text = rect(row.min.x + 58.0, row.min.y, row.width() * 0.6, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(1), ui.surface.text());
        self.write(ui, self.turn(row, text), self.say(*word), style, color);
        self.arrow(ui, row);
        if r.clicked {
            self.turn_to(page);
        }
    }

    fn logo(&self, ui: &mut Ui, row: Rect) {
        let color = ui.surface.text();
        let logo = self.turn(row, rect(row.min.x, row.min.y, 64.0, 64.0));
        if let Some(picture) = picture(ui, &self.logo_file(128)) {
            ui.painter().image(logo, 0.0, picture);
        }
        // The system and the desktop count their versions apart.
        static SYSTEM: LazyLock<String> = LazyLock::new(system::name);
        let desktop = concat!("Plumora ", env!("CARGO_PKG_VERSION"));
        let names = if self.whole { [SYSTEM.as_str(), desktop] } else { [desktop, SYSTEM.as_str()] };
        let line = |top: f32, height: f32| {
            self.turn(row, rect(row.min.x + 80.0, row.min.y + top, row.width() - 80.0, height))
        };
        let bold = TextStyle::new(20.0).weight(Weight::Bold).max_lines(1);
        self.write(ui, line(6.0, 28.0), names[0], bold, color);
        let quiet = ui.surface.secondary();
        self.write(ui, line(36.0, 22.0), names[1], TextStyle::new(14.0).max_lines(1), quiet);
    }

    /// How far something is, with a text that says what that means. Returns where the hand has put it.
    fn show_slider(
        &self,
        ui: &mut Ui,
        row: Rect,
        number: (usize, usize),
        (word, value, text, act): (Word, f32, &str, Act),
    ) -> Option<f32> {
        let end = self.name_of(ui, row, self.say(word));
        let state = self.turn(end, rect(end.max.x - 64.0, end.min.y, 64.0, end.height()));
        self.state_of(ui, state, text);
        let before = value.clamp(0.0, 1.0);
        let (mut now, label) = (before, self.say(word));
        let slider = self.turn(end, rect(end.min.x, end.min.y, end.width() - 74.0, end.height()));
        if let ends @ (_, 2.0..) = self.span(act) {
            told::measure(ui, slider, ends);
        }
        ui.at(Id::new(("slide", number)), slider, |ui| ui.add(Slider::new(label, &mut now, 0.0..=1.0)));
        (now != before).then_some(now)
    }

    /// The way to a list, with what is chosen in it.
    fn show_way(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        number: (usize, usize),
        (name, now, act): (&str, &str, Act),
    ) {
        let r = spot(ui, ("list", number), row, false);
        // What has a picture of its own shows it before its name.
        let drawing = match act {
            Act::Opener(kind) => KINDS.get(kind).map(|kind| kind.picture),
            Act::PluggedIn(sort) => drives::Sort::ALL.get(sort).map(|(sort, _)| sort.picture()),
            Act::Event(event) => sounds::OF_EVENTS.get(usize::from(event)).map(|(_, drawing)| *drawing),
            _ => None,
        };
        let has_sign = self.reaction_of(act).is_some();
        let end = if has_sign || drawing.is_some() {
            match drawing {
                Some(drawing) => show_drawing(ui, self.sign_of(row), drawing),
                None => self.sign_of_place(ui, self.sign_of(row), act),
            }
            let rest = rect(row.min.x + 42.0, row.min.y, row.width() - 42.0, row.height());
            self.name_of(ui, self.turn(row, rest), name)
        } else {
            self.name_of(ui, row, name)
        };
        self.state_and_arrow(ui, row, end, now);
        if r.clicked {
            self.settings.list = Some(act);
            self.settings.has_parts = false;
        }
    }

    /// The battery of something else than the computer, with its picture.
    fn show_battery_of(&self, ui: &mut Ui, row: Rect, device: &crate::power::Device) {
        show_drawing(ui, self.sign_of(row), drawing_of(device.kind));
        let rest = self.turn(row, rect(row.min.x + 42.0, row.min.y, row.width() - 42.0, row.height()));
        let end = self.name_of(ui, rest, &self.name_of_device(device));
        let sign = if device.charging { "⚡ " } else { "" };
        self.show_part(ui, end, device.level as f32 / 100.0, &format!("{sign}{}%", device.level));
    }

    fn how_full(&self, ui: &mut Ui, row: Rect, word: Word, part: f32, text: &str) {
        passage(ui, ("full", word as usize), row);
        let end = self.name_of(ui, row, self.say(word));
        self.show_part(ui, end, part, text);
    }

    fn show_part(&self, ui: &mut Ui, end: Rect, part: f32, text: &str) {
        let state = self.turn(end, rect(end.max.x - 130.0, end.min.y, 130.0, end.height()));
        self.state_of(ui, state, text);
        let bar = self.turn(end, rect(end.min.x, end.center().y - 4.0, end.width() - 142.0, 8.0));
        let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
        ui.painter().fill(bar, 4.0, ground);
        let full = rect(bar.min.x, bar.min.y, (bar.width() * part.clamp(0.0, 1.0)).max(8.0), 8.0);
        ui.painter().fill(self.turn(bar, full), 4.0, accent);
    }

    /// Whether the new picture of the screen is good, for so many seconds.
    fn ask_to_keep(&mut self, ui: &mut Ui, row: Rect, number: (usize, usize), seconds: u64) {
        let text = format!("{} ({seconds})", self.say(Word::KeepScreen));
        announce(ui, self.say(Word::KeepScreen));
        let place = rect(row.min.x + 16.0, row.min.y, row.width() - 260.0, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(2), ui.surface.text());
        self.write(ui, self.turn(row, place), &text, style, color);
        let end = self.turn(row, rect(row.max.x - 230.0, row.min.y + 10.0, 216.0, ROW - 20.0));
        let words = [(self.name(Word::Keep), true), (self.name(Word::Undo), false)];
        match self.one_of(ui, end, number, &words) {
            Some(0) => {
                self.settings.before = None;
                system::keep_screens(&self.settings.screens);
            }
            Some(_) => self.undo_screens(),
            None => {}
        }
    }

    /// The name of a row that has a picture before it.
    pub(super) fn name_beside(&self, ui: &mut Ui, row: Rect, name: &str) {
        let text = rect(row.min.x + 58.0, row.min.y, row.width() - 110.0, row.height());
        let (style, color) = (TextStyle::new(13.5).max_lines(1), ui.surface.text());
        self.label(ui, self.turn(row, text), name, style, color);
    }

    /// Where the picture of a row stands.
    pub(super) fn sign_of(&self, row: Rect) -> Rect {
        self.turn(row, rect(row.min.x + 14.0, row.min.y + 11.0, 30.0, 30.0))
    }

    /// Writes the name of a row, and returns the room at its end.
    pub(in crate::shell) fn name_of(&self, ui: &mut Ui, row: Rect, name: &str) -> Rect {
        let color = ui.surface.text();
        let half = row.width() * 0.4;
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, half - 20.0, row.height()));
        self.write(ui, text, name, TextStyle::new(13.5).max_lines(2), color);
        self.turn(
            row,
            rect(row.min.x + half, row.min.y + 10.0, row.width() - half - 14.0, row.height() - 20.0),
        )
    }

    /// What is so, at the end of a row.
    pub(in crate::shell) fn state_of(&self, ui: &mut Ui, place: Rect, text: &str) {
        let quiet = ui.surface.secondary();
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, place, text, TextStyle::new(13.0).max_lines(1), quiet, side);
    }

    /// What is so, in the room behind the name of a row that leads somewhere.
    pub(super) fn state_and_arrow(&self, ui: &mut Ui, row: Rect, end: Rect, text: &str) {
        let state = rect(end.min.x, end.min.y, end.width() - 26.0, end.height());
        self.state_of(ui, self.turn(end, state), text);
        self.arrow(ui, row);
    }

    pub(super) fn arrow(&self, ui: &mut Ui, row: Rect) {
        let color = ui.surface.text();
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        let way = if self.language.starts_right() { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        ui.painter().icon(sign, 16.0, way, color);
    }

    fn switch(&self, ui: &mut Ui, row: Rect, word: Word, on: bool) -> bool {
        let r = spot(ui, ("switch", word as usize), row, false);
        is_a(ui, &r, Role::Switch, |node| node.toggled(on));
        let color = ui.surface.text();
        let text = self.turn(row, rect(row.min.x + 16.0, row.min.y, row.width() - 90.0, row.height()));
        self.write(ui, text, self.say(word), TextStyle::new(13.5).max_lines(2), color);
        let place = self.turn(row, rect(row.max.x - 58.0, row.center().y - 12.0, 44.0, 24.0));
        self.show_switch(ui, r.id, place, on);
        r.clicked
    }

    pub(in crate::shell) fn show_switch(&self, ui: &mut Ui, id: Id, place: Rect, on: bool) {
        let ground = if on { ui.ctx.theme.accent } else { ui.surface.secondary().fade(0.5) };
        ui.painter().fill(place, 12.0, ground);
        let along = ui.ctx.animate(id.with("along"), if on { 1.0 } else { 0.0 }, Motion::SMOOTH);
        let knob = self.turn(place, rect(place.min.x + 3.0 + 20.0 * along, place.min.y + 3.0, 18.0, 18.0));
        ui.painter().fill(knob, 9.0, Color::WHITE);
    }

    /// The arrows to the corners of the screen in words. Others are words already, or names of keys.
    fn name_of_sign(&self, sign: &str) -> String {
        let (high, side) = match sign {
            "\u{2196}" => (Word::Above, Word::AtLeft),
            "\u{2197}" => (Word::Above, Word::AtRight),
            "\u{2199}" => (Word::Below, Word::AtLeft),
            "\u{2198}" => (Word::Below, Word::AtRight),
            "\u{2014}" => return self.say(Word::Nothing).to_string(),
            _ => return sign.to_string(),
        };
        format!("{}, {}", self.say(high), self.say(side))
    }

    /// Buttons side by side, of which one is on. Returns the one that was clicked.
    pub(in crate::shell) fn one_of(
        &self,
        ui: &mut Ui,
        place: Rect,
        name: impl std::hash::Hash + Copy,
        choices: &[(String, bool)],
    ) -> Option<usize> {
        let part = (place.width() + 6.0) / choices.len().max(1) as f32 - 6.0;
        // A sign alone is drawn larger than a word.
        let style =
            |text: &str| TextStyle::new(if text.chars().count() == 1 { 20.0 } else { 12.5 }).max_lines(1);
        let needs: Vec<f32> =
            choices.iter().map(|(text, _)| width_of(ui, text, &style(text), 400.0) + 12.0).collect();
        let mut x = place.min.x;
        let mut clicked = None;
        for (index, ((text, on), width)) in choices.iter().zip(share_width(&needs, part)).enumerate() {
            let place = self.turn(place, rect(x, place.min.y, width, place.height()));
            let (r, ink) = tile(ui, ("one of", name, index), place, *on);
            told::tell(ui, (r.id, r.rect), Role::Radio, &self.name_of_sign(text), |node| node.selected(*on));
            label(ui, place.shrink(3.0), text, style(text), ink, 0.5);
            x += width + 6.0;
            if r.clicked {
                clicked = Some(index);
            }
        }
        clicked
    }

    fn more(&mut self, ui: &mut Ui, row: Rect) {
        let r = spot(ui, "more", row, false);
        let is_open = self.shows_all();
        is_a(ui, &r, Role::Button, |node| node.expanded(is_open));
        let accent = ui.ctx.theme.accent;
        let is_date = self.settings.list.is_some();
        let word = if is_date { Word::OwnForm } else { Word::More };
        let bold = TextStyle::new(13.5).weight(Weight::Bold).max_lines(1);
        let text = rect(row.min.x + 16.0, row.min.y, row.width() - 70.0, row.height());
        self.write(ui, self.turn(row, text), self.say(word), bold, accent);
        let way = if self.shows_all() { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
        let sign = self.turn(row, rect(row.max.x - 38.0, row.min.y, 24.0, row.height())).center();
        ui.painter().icon(sign, 16.0, way, accent);
        if r.clicked {
            let own = &mut self.settings;
            let open = if own.list.is_some() { &mut own.has_parts } else { &mut own.is_open };
            *open = !*open;
        }
    }

    /// The way to a program that changes the rest.
    fn door(&mut self, ui: &mut Ui, row: Rect, door: usize) {
        let (drawing, word, command) = PAGES[door];
        let color = ui.surface.text();
        let r = spot(ui, ("door", door), row, false);
        show_drawing(ui, self.sign_of(row), drawing);
        let text = self.turn(row, rect(row.min.x + 58.0, row.min.y, row.width() * 0.5, row.height()));
        self.label(ui, text, self.say(word), TextStyle::new(13.5).max_lines(1), color);
        let state = match word {
            Word::Bluetooth => Some(match self.bluetooth {
                Some(true) => Word::On,
                Some(false) => Word::Off,
                None => Word::Missing,
            }),
            _ => None,
        };
        if word == Word::MadeBy {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, "Thirawat27");
        }
        if let Some(state) = state {
            let end = self.turn(row, rect(row.max.x - 220.0, row.min.y, 176.0, row.height()));
            self.state_of(ui, end, self.say(state));
        }
        self.arrow(ui, row);
        if r.clicked {
            self.open = None;
            // Where the program is not there, this offers to install it.
            match command {
                [program, words @ ..] if !apps::is_there(program) && *program != "undora" => {
                    run(&[&["undora", "need", program], words].concat());
                }
                _ => run(command),
            }
        }
    }
}

fn row_height(row: &Row, width: f32) -> f32 {
    match row {
        Row::Looks => (width - 18.0) / 2.0 * 9.0 / 16.0 + 40.0,
        Row::Papers => {
            let lines = (PAPERS.len() + 1).div_ceil(IN_A_ROW) as f32;
            24.0 + lines * (paper_size(width).y + BETWEEN) - BETWEEN
        }
        Row::Screens => 170.0,
        Row::Networks(height) => *height,
        Row::DatePreview => small::CORNER,
        Row::BarPreview => small::DESKTOP,
        Row::Forms(_) => Shell::height_of_forms(),
        Row::Logo => 68.0,
        Row::PenTest => gear::TEST,
        Row::Sound(part) => part.height(),
        Row::TitleBar => frames::TITLE_ROW,
        Row::Bars => bars::SCREEN_ROW,
        Row::BarParts(parts) => bars::height_of_parts(parts, width),
        _ => shortcuts::height(row).unwrap_or(ROW),
    }
}
