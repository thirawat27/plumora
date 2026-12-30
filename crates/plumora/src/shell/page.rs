//! What another program shows or asks, in the look of the settings. See `undora_shared::page`.

use super::*;
use crate::page::{HERE, PAGE, is_there, tell};
use alovira::input::Key;
use compare::{Look, Side};
use std::collections::VecDeque;
use std::time::Instant;
use undora_shared::page::{Answer, Field, Mark, Page, Row, Way, wipe};

mod body;
mod lines;
mod strength;

pub(super) const EDGE: f32 = 24.0;
/// How often it is looked whether the program is still there that waits for the answer.
const ROUND: Duration = Duration::from_millis(500);
const HIGHEST: f32 = 690.0;
const BUTTON: f32 = 40.0;
const GAP: f32 = 16.0;

/// A page and what the person has done with it.
pub(super) struct Asked {
    page: Page,
    /// Where the program waits.
    place: PathBuf,
    /// No other page has the same one.
    number: u64,
    /// Since when the person has seen it.
    since: Option<Instant>,
    looked: Instant,
    is_shown: bool,
    /// Whether the person does not want to see that something is still being done.
    is_away: bool,
    height: f32,
    chosen: usize,
    ticks: Vec<bool>,
    values: Vec<String>,
    /// Which passwords can be read.
    is_bare: Vec<bool>,
    /// The row whose file is looked at, and what is in it.
    look: Option<(usize, Option<Look>)>,
}

/// All pages, the first one now and the others after it.
#[derive(Default)]
pub(super) struct Pages {
    all: VecDeque<Asked>,
    /// The last one, while it goes away.
    gone: Option<Asked>,
    count: u64,
}

impl Asked {
    fn new(page: Page, place: PathBuf, number: u64) -> Self {
        let first = page.rows.iter().position(|row| !row.id.is_empty()).unwrap_or(0);
        Self {
            place,
            number,
            since: None,
            looked: Instant::now(),
            is_shown: false,
            is_away: false,
            height: guess(&page),
            chosen: first,
            ticks: vec![true; page.rows.len()],
            values: page.fields.iter().map(value_of).collect(),
            is_bare: vec![false; page.fields.len()],
            look: None,
            page,
        }
    }

    fn answer(&self, button: &str) -> Answer {
        let of = |(_, row): (usize, &Row)| row.id.clone();
        let rows = self.page.rows.iter().enumerate();
        let rows = match self.page.way {
            Way::One => rows.skip(self.chosen).take(1).map(of).collect(),
            Way::Several => rows.filter(|(index, _)| self.ticks[*index]).map(of).collect(),
            Way::Facts | Way::Doors => Vec::new(),
        };
        Answer { button: button.to_string(), rows, fields: self.values.clone() }
    }

    fn row(&self, index: usize) -> Answer {
        let rows = vec![self.page.rows[index].id.clone()];
        Answer { button: "row".to_string(), rows, fields: Vec::new() }
    }

    /// How many seconds are left, if they are counted.
    fn left(&self) -> Option<u64> {
        let since = self.since.filter(|_| self.page.seconds > 0)?;
        Some(u64::from(self.page.seconds).saturating_sub(since.elapsed().as_secs()))
    }

    fn has_files(&self) -> bool {
        self.page.rows.iter().any(|row| !row.file.is_empty())
    }
}

/// What stands in a field at first. A password has room from the start: a text that grows would leave copies.
fn value_of(field: &Field) -> String {
    let mut value = String::with_capacity(if field.secret { 512 } else { 0 });
    value.push_str(&field.value);
    value
}

/// How wide a page is. A question is as wide as a line that is easy to read.
fn width(page: &Page) -> f32 {
    match page.way {
        _ if page.rows.is_empty() => 440.0,
        _ if page.rows.iter().any(|row| !row.file.is_empty()) => 940.0,
        _ if page.is_table() => 680.0,
        Way::Facts | Way::Doors if is_alone(page) => 560.0,
        // The groups stand beside each other.
        Way::Doors if groups(page) > 2 => 1060.0,
        Way::Facts | Way::Doors => 780.0,
        Way::One | Way::Several => 640.0,
    }
}

/// Whether the few cards of a page stand below each other.
fn is_alone(page: &Page) -> bool {
    matches!(page.way, Way::Facts | Way::Doors) && !page.is_table() && page.rows.len() < 4
}

/// How many groups the rows of a page have.
fn groups(page: &Page) -> usize {
    page.rows.chunk_by(|row, next| row.group == next.group).count()
}

/// About how high it is, until it is drawn for the first time and that is known.
fn guess(page: &Page) -> f32 {
    let room = if page.rows.is_empty() { 44.0 } else { 80.0 };
    let lines: f32 = page.text.lines().map(|line| (line.chars().count() as f32 / room).ceil().max(0.5)).sum();
    let rows = page.rows.len() as f32;
    let rows = match page.way {
        _ if page.is_table() => 40.0 + rows * 46.0,
        Way::Facts | Way::Doors => (rows / 2.0).ceil() * 76.0,
        Way::One | Way::Several => rows * 58.0,
    };
    (170.0 + lines * 20.0 + rows + page.fields.iter().map(field_height).sum::<f32>()).min(HIGHEST)
}

impl Shell {
    /// Takes a page from the program that waits at `place`. Without a file it only wants to know whether
    /// there is somebody who could.
    pub fn take_page(&mut self, file: &str, place: &str) -> Result<(), Box<dyn std::error::Error>> {
        let (file, place) = (Path::new(file), PathBuf::from(place));
        let folder = crate::socket().and_then(|own| own.parent().map(Path::to_path_buf));
        let is_ours = |path: &Path, start: &str| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            path.parent() == folder.as_deref() && name.starts_with(start)
        };
        if !is_ours(&place, crate::ANSWER) {
            return Err("nobody waits there".into());
        }
        if !file.as_os_str().is_empty() {
            if !is_ours(file, PAGE) {
                return Err("this is no page".into());
            }
            let page = crate::page::read(file)?;
            // The program may be ended at any time, and then nobody else would take it away.
            _ = std::fs::remove_file(file);
            self.add_page(Page::from_text(&page), place.clone());
        }
        Ok(tell(&place, HERE)?)
    }

    /// A question comes before what is only being done.
    pub(super) fn add_page(&mut self, page: Page, place: PathBuf) {
        self.pages.count += 1;
        let asked = Asked::new(page, place, self.pages.count);
        let all = &mut self.pages.all;
        let index = if asked.page.busy {
            all.len()
        } else {
            all.iter().position(|known| known.page.busy).unwrap_or(all.len())
        };
        all.insert(index, asked);
        if let Some(second) = all.get_mut(1).filter(|_| index == 0) {
            second.is_shown = false;
        }
    }

    /// Tells how far something is that the desktop does itself. Without a share its page goes away.
    pub(super) fn set_share(&mut self, place: &Path, share: Option<u8>) {
        let Some(index) = self.pages.all.iter().position(|asked| asked.place == place) else { return };
        if share.is_none() {
            let asked = self.pages.all.remove(index);
            self.pages.gone = asked.filter(|asked| asked.is_shown);
        } else if let Some(row) = self.pages.all[index].page.rows.first_mut() {
            row.share = share;
        }
    }

    /// Shows the first page unless something else is open, and tells the program when it was closed.
    pub fn follow_pages(&mut self) {
        loop {
            let open = self.open;
            let Some(first) = self.pages.all.front_mut() else {
                if open == Some(View::Page) {
                    self.open = None;
                }
                return;
            };
            if first.looked.elapsed() >= ROUND {
                first.looked = Instant::now();
                if !is_there(&first.place) {
                    _ = std::fs::remove_file(&first.place);
                    self.end_page(None);
                    continue;
                }
            }
            match open {
                Some(View::Page) | None if first.left() == Some(0) => self.end_page(None),
                // Closed by the person. What is being done goes on, and nobody has to look at it.
                None if first.is_shown && first.page.busy => (first.is_shown, first.is_away) = (false, true),
                None if first.is_shown => self.end_page(None),
                None if first.is_away => return,
                // Another question stood before it, and is answered.
                Some(View::Page) if first.is_away => {
                    self.open = None;
                    return;
                }
                None | Some(View::Page) if !first.is_shown => {
                    first.is_shown = true;
                    first.since.get_or_insert_with(Instant::now);
                    (self.open, self.page_moved, self.pages.gone) = (Some(View::Page), true, None);
                    return;
                }
                None | Some(View::Page) => return,
                Some(_) => {
                    first.is_shown = false;
                    return;
                }
            }
        }
    }

    /// Whether the first page only says that something is being done.
    pub fn is_page_busy(&self) -> bool {
        self.pages.all.front().is_some_and(|first| first.page.busy)
    }

    /// Whether a click beside it leaves it open: somebody waits for the answer.
    pub fn is_asked(&self) -> bool {
        let first = self.pages.all.front().filter(|_| self.open == Some(View::Page));
        first.is_some_and(|first| !first.page.yes.is_empty() || first.page.busy)
    }

    fn end_page(&mut self, answer: Option<Answer>) {
        let Some(mut first) = self.pages.all.pop_front() else { return };
        // An empty one says that the page was closed.
        let mut text = answer.as_ref().map_or(String::new(), Answer::to_text);
        if let Err(error) = tell(&first.place, &text) {
            eprintln!("{}: {error}", first.place.display());
        }
        // One of them can be a password.
        wipe(&mut text);
        answer.into_iter().for_each(|mut answer| answer.wipe());
        first.values.iter_mut().for_each(wipe);
        self.pages.gone = Some(first);
    }

    pub(super) fn page_size(&self) -> (f32, f32) {
        let first = self.pages.all.front().or(self.pages.gone.as_ref());
        first.map_or((480.0, 200.0), |asked| (width(&asked.page), asked.height))
    }

    /// How much a page can hold on this screen, from its first line to its buttons.
    fn highest_page(&self) -> f32 {
        let screen = self.room().y - self.board_height() - 2.0 * MARGIN;
        HIGHEST.min(screen) - 2.0 * EDGE
    }

    pub(super) fn show_asked(&mut self, ui: &mut Ui) {
        // While it goes away it looks as it was.
        if self.open != Some(View::Page)
            && let Some(mut gone) = self.pages.gone.take()
        {
            let area = ui.area();
            ui.at(Id::new(("asked", gone.number)), area, |ui| _ = self.show_whole(ui, &mut gone));
            self.pages.gone = Some(gone);
            return;
        }
        let Some(mut first) = self.pages.all.pop_front() else { return };
        let area = ui.area();
        let answer =
            ui.at(Id::new(("asked", first.number)), area, |ui| self.show_whole(ui, &mut first)).inner;
        self.pages.all.push_front(first);
        match answer {
            Some(Done::Answer(answer)) => {
                self.end_page(Some(answer));
                self.follow_pages();
            }
            // `follow_pages` sees that.
            Some(Done::Close) => self.open = None,
            None => {}
        }
        ui.ctx.request_repaint_after(ROUND);
    }

    fn show_whole(&mut self, ui: &mut Ui, asked: &mut Asked) -> Option<Done> {
        let area = ui.area();
        let (mut done, mut top) = (None, area.min.y);
        if asked.page.rows.is_empty() {
            top = self.show_note(ui, asked, &mut done);
        } else {
            top = self.show_title(ui, asked, top, &mut done);
            top = self.show_state(ui, asked, top);
        }
        self.tell_page(ui, &asked.page);
        let mut wanted = top - area.min.y;
        let (fields, buttons) =
            (self.fields_height(asked), if has_buttons(&asked.page) { BUTTON } else { 0.0 });
        let below = fields + if buttons > 0.0 { buttons + GAP } else { 0.0 };
        if !asked.page.rows.is_empty() {
            let room = rect(area.min.x, top, area.width(), (area.max.y - below - top).max(60.0));
            let high = self.show_rows(ui, asked, room, &mut done);
            wanted += high;
            top += high.min(room.height());
        }
        self.show_fields(ui, asked, rect(area.min.x, top + GAP, area.width(), fields), &mut done);
        let foot = rect(area.min.x, area.max.y - buttons, area.width(), buttons);
        self.show_buttons(ui, asked, foot, &mut done);
        self.follow_keys(ui, asked, &mut done);
        let wanted = (wanted + below + 2.0 * EDGE).ceil().min(HIGHEST);
        if (wanted - asked.height).abs() >= 1.0 {
            asked.height = wanted;
            self.page_moved = true;
        }
        done
    }

    pub(super) fn name_of_page(&self) -> String {
        self.pages.all.front().map_or(String::new(), |asked| asked.page.title.clone())
    }

    /// A page comes by itself, so what it says is read out.
    fn tell_page(&self, ui: &mut Ui, page: &Page) {
        if ui.ctx.accessibility() {
            let texts = [&page.title, &page.head, &page.text].map(|text| text.trim().replace('\n', ". "));
            let texts: Vec<String> = texts.into_iter().filter(|text| !text.is_empty()).collect();
            announce(ui, &texts.join(". "));
        }
    }

    /// The keys that do not belong to a field or a button.
    fn follow_keys(&self, ui: &mut Ui, asked: &mut Asked, done: &mut Option<Done>) {
        let page = &asked.page;
        if page.busy {
            return;
        }
        if page.way == Way::One {
            for (key, by) in [(Key::Up, -1), (Key::Down, 1)] {
                while ui.ctx.input.take_key(key) {
                    let last = page.rows.len().saturating_sub(1);
                    asked.chosen = asked.chosen.saturating_add_signed(by).min(last);
                }
            }
        }
        let is_free = ui.ctx.focus().is_none() && page.way != Way::Doors;
        if is_free && done.is_none() && ui.ctx.input.take_key(Key::Enter) && page.enter {
            *done = Some(if page.yes.is_empty() { Done::Close } else { Done::Answer(asked.answer("yes")) });
        }
    }

    /// The picture, the name and the button that closes, above rows.
    fn show_title(&self, ui: &mut Ui, asked: &Asked, top: f32, done: &mut Option<Done>) -> f32 {
        let area = ui.area();
        let color = ui.surface.text();
        show_drawing(ui, self.turn(area, rect(area.min.x, top, 38.0, 38.0)), &asked.page.icon);
        let bold = TextStyle::new(18.0).weight(Weight::Bold).max_lines(1);
        let title = rect(area.min.x + 52.0, top, area.width() - 104.0, 38.0);
        self.write(ui, self.turn(area, title), &asked.page.title, bold, color);
        self.show_close(ui, done);
        top + 38.0 + GAP
    }

    fn show_close(&self, ui: &mut Ui, done: &mut Option<Done>) {
        let area = ui.area();
        let place = self.turn(area, rect(area.max.x - 32.0, area.min.y + 3.0, 32.0, 32.0));
        let (r, color) = (spot(ui, "close", place, false), ui.surface.secondary());
        named(ui, &r, self.say(Word::Close));
        ui.painter().icon(place.center(), 18.0, icons::CLOSE, color);
        if r.clicked {
            *done = Some(Done::Close);
        }
    }

    /// How everything stands, on a ground of its color, or else only the text.
    fn show_state(&self, ui: &mut Ui, asked: &Asked, top: f32) -> f32 {
        let area = ui.area();
        let page = &asked.page;
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let small = TextStyle::new(13.0);
        if page.head.is_empty() {
            if page.text.is_empty() {
                return top;
            }
            return self.lines(ui, area, top, area.width(), &page.text, small, Some(quiet), None) + 12.0;
        }
        let bold = TextStyle::new(16.5).weight(Weight::Bold);
        let wide = area.width() - 100.0;
        let start = area.min.x + 80.0;
        let inner = rect(start, top, wide, 0.0);
        let mut end = self.lines(ui, inner, 0.0, wide, &page.head, bold, None, None);
        if !page.text.is_empty() {
            end = self.lines(ui, inner, end + 2.0, wide, &page.text, small, None, None);
        }
        let ground = rect(area.min.x, top, area.width(), (end + 32.0).max(80.0));
        let tone = tone(ui, page.mark);
        ui.painter().fill(ground, 16.0, tone.fade(0.13));
        let sign = self.turn(ground, rect(ground.min.x + 20.0, ground.center().y - 21.0, 42.0, 42.0));
        show_mark(ui, sign, page.mark);
        // The texts are turned with the ground on which they stand.
        let inner = self.turn(ground, rect(start, top, wide, ground.height()));
        let mut line = top + (ground.height() - end) / 2.0;
        line = self.lines(ui, inner, line, wide, &page.head, bold, Some(color), None);
        if !page.text.is_empty() {
            self.lines(ui, inner, line + 2.0, wide, &page.text, small, Some(quiet), None);
        }
        ground.max.y + GAP
    }

    /// A picture, a name and a text below each other in the middle, and a bar while something is being done.
    fn show_note(&self, ui: &mut Ui, asked: &Asked, done: &mut Option<Done>) -> f32 {
        let area = ui.area();
        let page = &asked.page;
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        show_drawing(ui, rect(area.center().x - 30.0, area.min.y, 60.0, 60.0), &page.icon);
        let corner = if page.busy { Some(icons::CHEVRON_DOWN) } else { None };
        // A button below closes it as well.
        if let Some(icon) = corner.or(page.no.is_empty().then_some(icons::CLOSE)) {
            let place = self.turn(area, rect(area.max.x - 32.0, area.min.y, 32.0, 32.0));
            let r = spot(ui, "close", place, false);
            named(ui, &r, self.say(if page.busy { Word::PutAside } else { Word::Close }));
            ui.painter().icon(place.center(), 18.0, icon, quiet);
            if r.clicked {
                *done = Some(Done::Close);
            }
        }
        let bold = TextStyle::new(18.0).weight(Weight::Bold);
        // In a form the head says why it has come back.
        let is_back = !page.fields.is_empty() && page.mark != Mark::None && !page.head.is_empty();
        let head = if page.head.is_empty() || is_back { &page.title } else { &page.head };
        let wide = area.width();
        let mut top = self.lines(ui, area, area.min.y + 72.0, wide, head, bold, Some(color), Some(0.5));
        if !page.text.is_empty() {
            top += 4.0;
            let mut style = TextStyle::new(14.0);
            style.line_height = 1.42;
            let high = self.lines(ui, area, 0.0, wide, &page.text, style, None, None);
            // A few lines look well in the middle; more of them are easier to read from one side.
            let side = (high < style.size * 1.42 * 4.6).then_some(0.5);
            let below = self.fields_height(asked) + if has_buttons(page) { BUTTON + GAP } else { 0.0 };
            // What is longer than the highest window can be rolled.
            let most = self.highest_page() - below - (top - area.min.y);
            if high > most {
                let room = (area.max.y - below - top).max(40.0);
                let window = rect(area.min.x, top, wide, room);
                ui.at(Id::new("text"), window, |ui| {
                    let scroll = Scroll::vertical();
                    if page.fields.is_empty() {
                        self.scroll_by_key(ui, &scroll, high - room);
                    }
                    roll(ui, &scroll, room, |ui| {
                        let wide = wide - 12.0;
                        let high = self.lines(ui, window, 0.0, wide, &page.text, style, None, None);
                        let all = ui.allocate(vec2(wide, high));
                        self.lines(ui, all, all.min.y, wide, &page.text, style, Some(color), side);
                    });
                });
            } else {
                self.lines(ui, area, top, wide, &page.text, style, Some(color), side);
            }
            top += high;
        }
        if is_back {
            let small = TextStyle::new(13.5).weight(Weight::Medium);
            let wide = area.width() - 62.0;
            let high = self.lines(ui, Rect::ZERO, 0.0, wide, &page.head, small, None, None);
            let ground = rect(area.min.x, top + 10.0, area.width(), high + 20.0);
            let tone = tone(ui, page.mark);
            ui.painter().fill(ground, 12.0, tone.fade(0.16));
            let sign = rect(ground.min.x + 14.0, ground.center().y - 11.0, 22.0, 22.0);
            show_mark(ui, self.turn(ground, sign), page.mark);
            let text = self.turn(ground, rect(ground.min.x + 48.0, ground.min.y, wide, high));
            self.lines(ui, text, ground.min.y + 11.0, wide, &page.head, small, Some(color), None);
            top = ground.max.y;
        }
        if page.busy {
            let bar = rect(area.min.x, top + GAP, area.width(), 6.0);
            self.show_moving(ui, bar);
            top = bar.max.y;
        }
        top
    }

    /// Something goes on, and nobody knows for how long.
    fn show_moving(&self, ui: &mut Ui, bar: Rect) {
        let (ground, accent) = (ui.surface.strong_fill(), ui.ctx.theme.accent);
        ui.painter().fill(bar, 3.0, ground);
        let part = bar.width() * 0.3;
        // It goes there and back, slower at both ends.
        let along = if self.still { 0.5 } else { 0.5 - 0.5 * (ui.ctx.time() * 1.8).cos() as f32 };
        let place = rect(bar.min.x + (bar.width() - part) * along, bar.min.y, part, bar.height());
        ui.painter().fill(place, 3.0, accent);
        if !self.still {
            ui.ctx.request_repaint();
        }
    }

    fn fields_height(&self, asked: &Asked) -> f32 {
        let fields = &asked.page.fields;
        if fields.is_empty() { 0.0 } else { fields.iter().map(field_height).sum::<f32>() + GAP - 10.0 }
    }

    fn show_fields(&self, ui: &mut Ui, asked: &mut Asked, room: Rect, done: &mut Option<Done>) {
        let quiet = ui.surface.secondary();
        let count = asked.page.fields.len();
        let (mut ids, mut eyes) = (Vec::new(), Vec::new());
        let mut entered = None;
        let mut top = room.min.y;
        for (index, field) in asked.page.fields.iter().enumerate() {
            let row = rect(room.min.x, top + field_height(field) - 48.0, room.width(), 38.0);
            let label = rect(room.min.x + 2.0, top, room.width() - 4.0, 20.0);
            self.write(ui, label, &field.name, TextStyle::new(12.5).max_lines(1), quiet);
            top += field_height(field);
            if asked.is_new_password(index) {
                // The name of the field needs the start of the line.
                let end = rect(label.min.x + label.width() * 0.4, label.min.y, label.width() * 0.6, 20.0);
                self.show_strength(ui, self.turn(label, end), &asked.values[index]);
            }
            let value = &mut asked.values[index];
            if !field.choices.is_empty() {
                group(ui, Rect::from_min_max(label.min, row.max), &field.name);
                let choices: Vec<(String, bool)> =
                    field.choices.iter().map(|choice| (choice.clone(), choice == value)).collect();
                if let Some(chosen) = self.one_of(ui, row, ("choices", index), &choices) {
                    *value = field.choices[chosen].clone();
                }
                continue;
            }
            ui.at(Id::new(("field", index)), row, |ui| {
                let widget = TextField::new("", value).name(field.name.as_str()).width(row.width());
                // The spaces keep room for the eye at the end.
                let widget =
                    if field.secret { widget.icon(icons::LOCK).suffix("\u{2003}\u{2003}") } else { widget };
                let is_hidden = field.secret && !asked.is_bare[index];
                let r = ui.add(if is_hidden { widget.password() } else { widget });
                if r.submitted(ui) {
                    entered = Some(ids.len());
                }
                ids.push(r.id);
            });
            if field.secret {
                let eye = self.turn(row, rect(row.max.x - 38.0, row.min.y + 4.0, 32.0, 30.0));
                // The Tab key goes to the next field first, and to this after all of them.
                let id = ui.name(("eye", index));
                let r = ui.interact(id, eye, Sense::Click);
                eyes.push(r);
                told::tell(ui, (id, eye), Role::Switch, self.say(Word::ShowPassword), |node| {
                    node.toggled(asked.is_bare[index])
                });
                if r.hovered {
                    ui.ctx.set_cursor(Cursor::Hand);
                }
                let icon = if asked.is_bare[index] { icons::EYE_OFF } else { icons::EYE };
                ui.painter().icon(eye.center(), 18.0, icon, quiet);
                if r.clicked {
                    asked.is_bare[index] = !asked.is_bare[index];
                }
            }
        }
        for eye in &eyes {
            ui.focusable(eye);
            ui.focus_ring(eye.id, eye.rect, 8.0);
        }
        // Somebody can type at once.
        let first = !ui.ctx.get::<bool>(Id::new(("typed", asked.number)));
        if let Some(id) = ids.first().filter(|_| first && count > 0) {
            ui.ctx.set_focus(Some(*id));
            ui.ctx.set(Id::new(("typed", asked.number)), true);
        }
        // Enter goes to the next field, and after the last one it says yes.
        if let Some(index) = entered {
            match ids.get(index + 1) {
                Some(next) => ui.ctx.set_focus(Some(*next)),
                None => *done = Some(Done::Answer(asked.answer("yes"))),
            }
        }
    }

    fn show_buttons(&self, ui: &mut Ui, asked: &Asked, room: Rect, done: &mut Option<Done>) {
        let page = &asked.page;
        let style = TextStyle::new(13.5).weight(Weight::Semibold).max_lines(1);
        let no = match asked.left() {
            Some(left) if !page.no.is_empty() => format!("{} ({left})", page.no),
            _ => page.no.clone(),
        };
        let mut all = vec![("no", no.as_str(), false), ("yes", page.yes.as_str(), true)];
        // Without a question the button that closes is the main one.
        if page.yes.is_empty() && page.more.is_empty() && page.rows.is_empty() {
            all = vec![("no", no.as_str(), true)];
        }
        all.retain(|(_, label, _)| !label.is_empty());
        let count = all.len() + page.more.len();
        let part = (room.width() + 10.0) / count.max(1) as f32 - 10.0;
        let labels =
            page.more.iter().map(|(_, label)| label.as_str()).chain(all.iter().map(|(_, label, _)| *label));
        let needs: Vec<f32> = labels.map(|label| width_of(ui, label, &style, 400.0) + 24.0).collect();
        let widths = widths_of_buttons(&needs, room.width(), part);
        let mut places: Vec<(&str, &str, bool, f32, f32)> = Vec::new();
        let mut left = room.min.x;
        for ((word, label), wide) in page.more.iter().zip(&widths) {
            places.push((word, label, false, left, *wide));
            left += wide + 10.0;
        }
        let mut right = room.max.x;
        for ((word, label, is_main), wide) in all.iter().zip(&widths[page.more.len()..]).rev() {
            places.push((word, label, *is_main, right - wide, *wide));
            right -= wide + 10.0;
        }
        let mut clicked = None;
        for (word, label, is_main, left, wide) in places {
            let place = self.turn(room, rect(left, room.min.y, wide, room.height()));
            let (r, ink) = tile(ui, ("button", word), place, is_main);
            write(ui, place.shrink(4.0), label, style, ink, 0.5);
            if r.clicked {
                clicked = Some(word.to_string());
            }
        }
        if let Some(word) = clicked {
            *done = Some(if word == "no" { Done::Close } else { Done::Answer(asked.answer(&word)) });
        }
    }
}

/// How wide the buttons are for what is written on them. On a small page they fill the row, and all of them
/// are equally wide where that is enough for the longest.
fn widths_of_buttons(needs: &[f32], room: f32, part: f32) -> Vec<f32> {
    let longest = needs.iter().copied().fold(0.0, f32::max);
    if longest <= part {
        let wide = if room > 640.0 { (longest + 16.0).max(140.0).min(part) } else { part };
        return vec![wide; needs.len()];
    }
    share_width(needs, part)
}

enum Done {
    Answer(Answer),
    Close,
}

/// With its name above it, if it has one, and the space below it.
fn field_height(field: &Field) -> f32 {
    if field.name.is_empty() { 48.0 } else { 72.0 }
}

fn has_buttons(page: &Page) -> bool {
    !(page.yes.is_empty() && page.no.is_empty() && page.more.is_empty())
}

/// The color of what is good and what is not.
fn tone(ui: &Ui, mark: Mark) -> Color {
    let theme = &ui.ctx.theme;
    match mark {
        Mark::None => theme.accent,
        Mark::Good => theme.success,
        Mark::Care => theme.warning,
        Mark::Bad => theme.danger,
    }
}

/// A sign in a circle. Its form says the same as its color.
fn show_mark(ui: &mut Ui, place: Rect, mark: Mark) {
    let tone = tone(ui, mark);
    let icon = match mark {
        Mark::None => icons::INFO,
        Mark::Good => icons::CHECK,
        Mark::Care => icons::WARNING,
        Mark::Bad => icons::CLOSE,
    };
    ui.painter().fill(place, Corners::Capsule, tone);
    ui.painter().icon(place.center(), place.width() * 0.58, icon, tone.contrasting());
}

#[cfg(test)]
mod tests {
    use super::super::tests::frame;
    use super::body::LABEL;
    use super::*;
    use alovira::input::Event;
    use std::os::unix::net::UnixDatagram;

    /// A program that waits for the answer.
    struct Program {
        socket: UnixDatagram,
        place: PathBuf,
    }

    impl Program {
        fn new(name: &str) -> Self {
            let place = std::env::temp_dir().join(format!("undora-page-{name}-{}", std::process::id()));
            _ = std::fs::remove_file(&place);
            let socket = UnixDatagram::bind(&place).unwrap();
            socket.set_nonblocking(true).unwrap();
            Self { socket, place }
        }

        /// `None` while it still waits, and an empty one when the page was closed.
        fn hears(&self) -> Option<String> {
            let mut text = [0; 4096];
            let length = self.socket.recv(&mut text).ok()?;
            Some(String::from_utf8_lossy(&text[..length]).into_owned())
        }
    }

    impl Drop for Program {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.place);
        }
    }

    fn rows(count: usize) -> Vec<Row> {
        let row = |index: usize| Row {
            id: format!("id{index}"),
            icon: "disk".to_string(),
            name: format!("Name {index}"),
            text: "A text that says a little more".to_string(),
            value: "12 GB".to_string(),
            group: if index < 2 { "One" } else { "Two" }.to_string(),
            ..Row::default()
        };
        (0..count).map(row).collect()
    }

    fn question(way: Way, rows: Vec<Row>) -> Page {
        Page {
            title: "Title".to_string(),
            icon: "tools".to_string(),
            text: "Shall it be done?".to_string(),
            way,
            rows,
            yes: "Yes".to_string(),
            no: "No".to_string(),
            enter: true,
            ..Page::default()
        }
    }

    fn table(count: usize) -> Page {
        let row = |(index, row): (usize, Row)| Row {
            name: if index == 1 {
                "~/.config/a/very/long/path/to/a/file.of.settings".to_string()
            } else {
                row.name
            },
            now: if index == 2 { "\u{2013}".to_string() } else { "Own".to_string() },
            value: "From the folder that was chosen a moment ago".to_string(),
            text: String::new(),
            group: String::new(),
            ..row
        };
        let rows = rows(count).into_iter().enumerate().map(row).collect();
        let columns = ["What", "Now", "After"].map(str::to_string);
        Page { columns, ..question(Way::Facts, rows) }
    }

    fn open(page: Page, program: &Program) -> (Shell, Context) {
        let mut shell = Shell { screen: (1280, 800), still: true, ..Shell::default() };
        shell.add_page(page, program.place.clone());
        shell.follow_pages();
        assert_eq!(shell.open, Some(View::Page));
        let mut ctx = Context::new(alovira::text::TextEngine::new());
        // The second frame has the right size.
        for _ in 0..2 {
            frame(&mut shell, &mut ctx, View::Page, Vec::new());
        }
        (shell, ctx)
    }

    fn press(shell: &mut Shell, ctx: &mut Context, keys: &[Key]) {
        for key in keys {
            frame(shell, ctx, View::Page, vec![Event::Key(*key)]);
            frame(shell, ctx, View::Page, Vec::new());
        }
        shell.follow_pages();
    }

    fn click(shell: &mut Shell, ctx: &mut Context, at: Vec2) {
        let events = [Event::PointerMoved(at), Event::PointerDown, Event::PointerUp];
        for event in events {
            frame(shell, ctx, View::Page, vec![event]);
        }
        frame(shell, ctx, View::Page, Vec::new());
        shell.follow_pages();
    }

    #[test]
    fn enter_says_yes_only_where_it_may() {
        let program = Program::new("enter");
        let (mut shell, mut ctx) = open(question(Way::Facts, Vec::new()), &program);
        assert_eq!(program.hears(), None);
        press(&mut shell, &mut ctx, &[Key::Enter]);
        assert_eq!((program.hears().as_deref(), shell.open), (Some("button\tyes\n"), None));

        let page = Page { enter: false, ..question(Way::Facts, Vec::new()) };
        let (mut shell, mut ctx) = open(page, &program);
        press(&mut shell, &mut ctx, &[Key::Enter]);
        assert_eq!((program.hears(), shell.open), (None, Some(View::Page)));
        // As the Escape key does it.
        shell.open = None;
        shell.follow_pages();
        assert_eq!(program.hears().as_deref(), Some(""));
    }

    #[test]
    fn a_row_is_chosen_with_the_arrows() {
        let program = Program::new("arrows");
        let (mut shell, mut ctx) = open(question(Way::One, rows(40)), &program);
        press(&mut shell, &mut ctx, &[Key::Up, Key::Down, Key::Down, Key::Down, Key::Up, Key::Enter]);
        assert_eq!(program.hears().as_deref(), Some("button\tyes\nrow\tid2\n"));
        let (mut shell, mut ctx) = open(question(Way::One, rows(40)), &program);
        press(&mut shell, &mut ctx, &[Key::Down; 50]);
        press(&mut shell, &mut ctx, &[Key::Enter]);
        assert_eq!(program.hears().as_deref(), Some("button\tyes\nrow\tid39\n"));
    }

    #[test]
    fn a_click_reaches_what_stands_there() {
        let program = Program::new("click");
        let first = |shell: &Shell| {
            let (wide, _) = shell.size(View::Page);
            // Below the title, the text and the label of the group.
            vec2(wide as f32 / 3.0, MARGIN + EDGE + 38.0 + GAP + 30.0 + LABEL + 30.0)
        };
        let (mut shell, mut ctx) = open(question(Way::Several, rows(3)), &program);
        let at = first(&shell);
        click(&mut shell, &mut ctx, at);
        press(&mut shell, &mut ctx, &[Key::Enter]);
        // A click gives nothing the focus, and has taken the tick away.
        assert_eq!(program.hears().as_deref(), Some("button\tyes\nrow\tid1\nrow\tid2\n"));

        let doors = Page { yes: String::new(), no: String::new(), ..question(Way::Doors, rows(3)) };
        let (mut shell, mut ctx) = open(doors, &program);
        let at = first(&shell);
        click(&mut shell, &mut ctx, at);
        assert_eq!((program.hears().as_deref(), shell.open), (Some("button\trow\nrow\tid0\n"), None));
    }

    #[test]
    fn a_password_can_be_typed_at_once() {
        for next in [Key::Enter, Key::Tab] {
            let program = Program::new("password");
            let secret = |name: &str| Field { name: name.to_string(), secret: true, ..Field::default() };
            let page =
                Page { fields: vec![secret("One"), secret("Two")], ..question(Way::Facts, Vec::new()) };
            let (mut shell, mut ctx) = open(page, &program);
            let mut write = |text: &str, key: Key| {
                frame(&mut shell, &mut ctx, View::Page, vec![Event::Text(text.to_string())]);
                press(&mut shell, &mut ctx, &[key]);
            };
            write("pa ss", next);
            assert_eq!(program.hears(), None);
            write("ก\\", Key::Enter);
            assert_eq!(program.hears().as_deref(), Some("button\tyes\nfield\tpa ss\nfield\tก\\\\\n"));
            // Nothing of it stays in the desktop.
            assert!(shell.pages.gone.unwrap().values.iter().all(String::is_empty));
        }
    }

    #[test]
    fn a_page_goes_with_its_program() {
        let (program, other) = (Program::new("gone"), Program::new("next"));
        let (mut shell, _) = open(question(Way::Facts, Vec::new()), &program);
        shell.add_page(question(Way::One, rows(2)), other.place.clone());
        shell.follow_pages();
        assert_eq!(shell.pages.all.len(), 2);
        drop(program);
        shell.pages.all[0].looked -= ROUND;
        shell.follow_pages();
        assert_eq!((shell.pages.all.len(), shell.open), (1, Some(View::Page)));
        assert_eq!(other.hears(), None);
        assert!(shell.pages.all[0].is_shown);
    }

    #[test]
    fn a_question_comes_before_what_is_being_done() {
        let (work, asks) = (Program::new("work"), Program::new("asks"));
        let busy =
            Page { busy: true, yes: String::new(), no: String::new(), ..question(Way::Facts, Vec::new()) };
        let (mut shell, mut ctx) = open(busy, &work);
        assert!(shell.is_page_busy());
        shell.add_page(question(Way::Facts, Vec::new()), asks.place.clone());
        shell.follow_pages();
        assert!(!shell.is_page_busy());
        press(&mut shell, &mut ctx, &[Key::Enter]);
        assert_eq!(asks.hears().as_deref(), Some("button\tyes\n"));
        // Then the other one is seen again, until the person puts it away. It is never told that.
        assert!(shell.is_page_busy() && shell.open == Some(View::Page));
        shell.open = None;
        for _ in 0..2 {
            shell.follow_pages();
            assert_eq!((shell.open, shell.pages.all.len(), work.hears()), (None, 1, None));
        }
    }

    #[test]
    fn another_view_only_hides_a_question() {
        let program = Program::new("hides");
        let (mut shell, _) = open(question(Way::Facts, Vec::new()), &program);
        shell.open = Some(View::Start);
        shell.follow_pages();
        assert_eq!((shell.open, program.hears()), (Some(View::Start), None));
        shell.open = None;
        shell.follow_pages();
        assert_eq!((shell.open, program.hears()), (Some(View::Page), None));
    }

    #[test]
    fn a_question_can_end_by_itself() {
        let program = Program::new("time");
        let page = Page { seconds: 60, ..question(Way::Facts, Vec::new()) };
        let (mut shell, _) = open(page, &program);
        assert_eq!(program.hears(), None);
        shell.pages.all[0].since = Some(Instant::now() - Duration::from_secs(61));
        shell.follow_pages();
        assert_eq!((program.hears().as_deref(), shell.open), (Some(""), None));
    }

    #[test]
    fn only_what_waits_for_an_answer_can_be_answered() {
        let mut shell = Shell::default();
        for (file, place) in [("", "/etc/passwd"), ("/etc/passwd", "/tmp/undora-answer-1"), ("", "")] {
            assert!(shell.take_page(file, place).is_err(), "{file} {place}");
        }
        assert!(shell.pages.all.is_empty());
    }

    #[test]
    fn a_text_is_seen_to_its_end() {
        let shell = Shell { screen: (1366, 768), still: true, ..Shell::default() };
        assert!(shell.highest_page() > 500.0, "the room is that of the screen");
        // It broke into another line only where the bar for scrolling took its room.
        let text = "The programs of the folder are installed. A restore point is made before it happens.";
        let program = Program::new("end");
        for letters in 1..=text.len() {
            let page = Page { text: text[..letters].to_string(), ..question(Way::Facts, Vec::new()) };
            let mut shell = Shell { screen: (1366, 768), still: true, ..Shell::default() };
            shell.add_page(page, program.place.clone());
            shell.follow_pages();
            let mut ctx = Context::new(alovira::text::TextEngine::new());
            for _ in 0..3 {
                frame(&mut shell, &mut ctx, View::Page, Vec::new());
            }
            assert!(shell.size(View::Page).1 < 400);
        }
    }

    #[test]
    fn the_arrows_go_from_door_to_door() {
        let program = Program::new("doors");
        // Two beside each other in one group, and the next group below.
        let (mut shell, mut ctx) = open(question(Way::Doors, rows(4)), &program);
        press(&mut shell, &mut ctx, &[Key::Down, Key::Right, Key::Down, Key::Left, Key::Enter]);
        let answer = Answer::from_text(&program.hears().unwrap()).unwrap();
        assert_eq!((answer.button.as_str(), answer.rows), ("row", vec!["id2".to_string()]));
    }

    /// As many doors in as many groups as the tools of Undora OS have, with texts that need two lines.
    fn tools() -> Page {
        let row = |(index, row): (usize, Row)| Row {
            name: "A name of a tool that is quite long".to_string(),
            text: "What it does, in so many words that they go on below".to_string(),
            value: if index % 3 == 1 { "Off".to_string() } else { String::new() },
            group: ["This computer", "Files", "Programs", "Screen"]
                [usize::from(index > 4) + usize::from(index > 7) + usize::from(index > 10)]
            .to_string(),
            ..row
        };
        let rows = rows(13).into_iter().enumerate().map(row).collect();
        let text = String::new();
        Page { text, yes: String::new(), no: String::new(), ..question(Way::Doors, rows) }
    }

    #[test]
    fn all_tools_are_seen_at_once() {
        let program = Program::new("tools");
        for screen in [(1024, 768), (1280, 800), (1366, 768), (1920, 1080)] {
            let (mut shell, mut ctx) = open(tools(), &program);
            shell.screen = screen;
            frame(&mut shell, &mut ctx, View::Page, Vec::new());
            frame(&mut shell, &mut ctx, View::Page, Vec::new());
            let high = shell.pages.all[0].height;
            assert!(high < shell.highest_page() + 2.0 * EDGE, "{high} on {screen:?}");
        }
    }

    #[test]
    fn the_arrows_reach_every_group() {
        let program = Program::new("groups");
        for (screen, keys, last) in [
            ((1280, 800), &[Key::Down, Key::Right, Key::Right][..], "id12"),
            // Here it has to be rolled as well.
            ((800, 600), &[Key::Down, Key::Right][..], "id12"),
            ((800, 600), &[Key::Down][..], "id7"),
        ] {
            let (mut shell, mut ctx) = open(tools(), &program);
            shell.screen = screen;
            frame(&mut shell, &mut ctx, View::Page, Vec::new());
            press(&mut shell, &mut ctx, keys);
            press(&mut shell, &mut ctx, &[Key::Down; 9]);
            press(&mut shell, &mut ctx, &[Key::Enter]);
            let answer = Answer::from_text(&program.hears().unwrap()).unwrap();
            assert_eq!(answer.rows, [last.to_string()], "{screen:?}");
        }
    }

    #[test]
    fn a_long_word_on_a_button_gets_room() {
        assert_eq!(widths_of_buttons(&[80.0, 100.0], 392.0, 191.0), [191.0, 191.0]);
        assert_eq!(widths_of_buttons(&[80.0, 100.0], 700.0, 345.0), [140.0, 140.0]);
        let widths = widths_of_buttons(&[80.0, 260.0], 392.0, 191.0);
        assert!(widths[1] >= 260.0 && widths[0] >= 80.0 && (widths[0] + widths[1] - 382.0).abs() < 0.1);
        // Where there is no room for all, each gives a part.
        let widths = widths_of_buttons(&[300.0, 300.0], 392.0, 191.0);
        assert!((widths[0] + widths[1] - 382.0).abs() < 0.1);
    }

    #[test]
    fn every_page_fits_on_every_screen_in_every_language() {
        let program = Program::new("fits");
        let long = "A long text that needs more than one line on every screen that there is. ".repeat(4);
        let full = |index: usize, row: Row| Row {
            mark: [Mark::Good, Mark::Care, Mark::Bad, Mark::None][index % 4],
            text: if index.is_multiple_of(3) { long.clone() } else { row.text.clone() },
            action: if index % 4 == 1 { "Repair it".to_string() } else { String::new() },
            share: index.is_multiple_of(2).then_some(index as u8 * 9),
            ..row
        };
        let facts: Vec<Row> = rows(11).into_iter().enumerate().map(|(index, row)| full(index, row)).collect();
        let file = |row: Row| Row { file: "/etc/hostname".to_string(), ..row };
        let choices = vec!["One".to_string(), "Two".to_string()];
        let fields = vec![Field { secret: true, ..Field::default() }, Field { choices, ..Field::default() }];
        let pages = [
            question(Way::Facts, Vec::new()),
            Page { text: long.repeat(12), ..question(Way::Facts, Vec::new()) },
            Page { mark: Mark::Care, head: long.clone(), ..question(Way::Facts, facts) },
            question(Way::One, rows(60)),
            question(Way::One, rows(5).into_iter().map(file).collect()),
            question(Way::Several, rows(7)),
            question(Way::Doors, rows(13)),
            table(3),
            table(60),
            Page { fields: fields.clone(), ..question(Way::Facts, Vec::new()) },
            Page { mark: Mark::Care, head: long.clone(), fields, ..question(Way::Facts, Vec::new()) },
            Page { mark: Mark::Bad, head: long.clone(), ..question(Way::Facts, rows(1)) },
            Page { busy: true, ..question(Way::Facts, Vec::new()) },
        ];
        for language in 0..LANGUAGES.len() {
            for screen in [(800, 600), (1366, 768), (3840, 2160)] {
                for page in &pages {
                    let mut shell = Shell { screen, still: true, ..Shell::default() };
                    shell.language = Language::new(language);
                    shell.add_page(page.clone(), program.place.clone());
                    shell.follow_pages();
                    let mut ctx = Context::new(alovira::text::TextEngine::new());
                    for _ in 0..3 {
                        shell.page_moved = false;
                        frame(&mut shell, &mut ctx, View::Page, Vec::new());
                    }
                    assert!(!shell.page_moved, "it does not come to rest: {language} {screen:?} {page:?}");
                    let (wide, high) = shell.size(View::Page);
                    assert!(wide <= screen.0 && high <= screen.1, "{wide} {high}");
                }
            }
        }
    }

    #[test]
    fn every_question_can_be_heard() {
        let program = Program::new("heard");
        let field = |name: &str, secret: bool, choices: &[&str]| Field {
            name: name.to_string(),
            secret,
            choices: choices.iter().map(|choice| choice.to_string()).collect(),
            ..Field::default()
        };
        let mut all = vec![table(3)];
        for way in [Way::Facts, Way::Doors, Way::One, Way::Several] {
            all.push(question(way, rows(4)));
        }
        all[1].rows[1].action = "Repair".to_string();
        let fields =
            vec![field("Name", false, &[]), field("Password", true, &[]), field("Kind", false, &["A", "B"])];
        all.push(Page { fields, ..question(Way::Facts, Vec::new()) });
        for page in all {
            let way = page.way;
            let (mut shell, _) = open(page, &program);
            shell.language = Language::new(0);
            let parts = told::tests::go_through(&mut shell, View::Page);
            let news = parts.iter().find(|part| part.is_news).unwrap();
            assert_eq!(news.node.name, "Title. Shall it be done?", "{way:?}");
        }
    }

    #[test]
    fn what_was_put_away_stays_so_after_another_question() {
        let (work, asks) = (Program::new("away"), Program::new("later"));
        let busy =
            Page { busy: true, yes: String::new(), no: String::new(), ..question(Way::Facts, Vec::new()) };
        let (mut shell, mut ctx) = open(busy, &work);
        shell.open = None;
        shell.follow_pages();
        shell.add_page(question(Way::Facts, Vec::new()), asks.place.clone());
        shell.follow_pages();
        assert_eq!(shell.open, Some(View::Page));
        press(&mut shell, &mut ctx, &[Key::Enter]);
        assert_eq!(asks.hears().as_deref(), Some("button\tyes\n"));
        shell.follow_pages();
        assert_eq!((shell.open, shell.pages.all.len(), work.hears()), (None, 1, None));
    }
}
