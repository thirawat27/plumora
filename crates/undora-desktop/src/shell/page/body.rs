//! The rows of a page: how things are, what can be chosen, and what is in a file.

use super::*;

pub(super) const LABEL: f32 = 28.0;
/// Between two cards.
const BETWEEN: f32 = 10.0;
/// How high a page with files is, whatever is in them.
const FILES: f32 = 470.0;
/// How wide the list beside a file is.
const LIST: f32 = 340.0;

/// Where the texts of a card with a picture begin.
const FACT: f32 = 58.0;

/// How high the names of the columns are, and a row of a table with one line.
const COLUMNS: f32 = 34.0;
const CELL: f32 = 46.0;

/// Where a row stands in the whole of them.
struct Spot {
    /// The number of the row, or that of the first one below a label.
    index: usize,
    is_label: bool,
    place: Rect,
    /// Whether it is the first one of its group.
    is_first: bool,
}

/// The parts of a door, see `door_parts`.
struct Door {
    /// How wide the sign with the value is.
    value: f32,
    /// How wide the texts may be.
    wide: f32,
    /// How high the name is, both texts, and the door.
    name: f32,
    whole: f32,
    high: f32,
}

fn door_name() -> TextStyle {
    TextStyle::new(13.5).weight(Weight::Semibold).max_lines(2)
}

fn door_text() -> TextStyle {
    TextStyle::new(12.5).max_lines(2)
}

fn cell_name() -> TextStyle {
    TextStyle::new(13.5).weight(Weight::Semibold).max_lines(2)
}

fn cell_text() -> TextStyle {
    TextStyle::new(13.0).max_lines(2)
}

/// Where the three columns begin in a row of a table and how wide they are, after the pictures.
fn columns(width: f32) -> [(f32, f32); 3] {
    let (start, gap) = (58.0, 16.0);
    let room = width - start - 16.0 - 2.0 * gap;
    let [first, second] = [0.42, 0.26].map(|part| (room * part).floor());
    [
        (start, first),
        (start + first + gap, second),
        (start + first + second + 2.0 * gap, room - first - second),
    ]
}

fn door_value() -> TextStyle {
    TextStyle::new(12.0).weight(Weight::Medium).max_lines(1)
}

/// A row that takes the whole width: it needs somebody, or says much.
fn is_wide(row: &Row) -> bool {
    !row.action.is_empty() || matches!(row.mark, Mark::Care | Mark::Bad) || row.text.chars().count() > 120
}

impl Shell {
    /// Returns how high all of them are, which can be more than the room.
    pub(super) fn show_rows(
        &mut self,
        ui: &mut Ui,
        asked: &mut Asked,
        room: Rect,
        done: &mut Option<Done>,
    ) -> f32 {
        if asked.page.is_table() {
            // The names of the columns stay where they are while the rows are rolled.
            let quiet = ui.surface.secondary();
            let small = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);
            for ((left, wide), name) in columns(room.width()).into_iter().zip(&asked.page.columns) {
                let place = rect(room.min.x + left, room.min.y, wide, COLUMNS - 6.0);
                self.write(ui, self.turn(room, place), name, small, quiet);
            }
            let below = rect(room.min.x, room.min.y + COLUMNS, room.width(), room.height() - COLUMNS);
            return COLUMNS + self.show_rolled(ui, asked, below, done);
        }
        if !asked.has_files() {
            return self.show_rolled(ui, asked, room, done);
        }
        let room = rect(room.min.x, room.min.y, room.width(), room.height().min(FILES));
        let list = self.turn(room, rect(room.min.x, room.min.y, LIST, room.height()));
        self.show_rolled(ui, asked, list, done);
        let rest = rect(room.min.x + LIST + GAP, room.min.y, room.width() - LIST - GAP, room.height());
        self.show_file(ui, asked, self.turn(room, rest));
        FILES
    }

    fn show_rolled(&self, ui: &mut Ui, asked: &mut Asked, room: Rect, done: &mut Option<Done>) -> f32 {
        let (spots, whole) = self.places(ui, &asked.page, room.width());
        if whole <= room.height() + 0.5 {
            self.show_spots(ui, asked, room.min, &spots, room.width(), done);
            return whole;
        }
        // The bar for scrolling stands beside them, where the page is empty.
        let window = rect(room.min.x, room.min.y, room.width() + 14.0, room.height());
        ui.at(Id::new("rows"), window, |ui| {
            let scroll = Scroll::vertical().height(room.height());
            if asked.page.way == Way::One {
                keep_in_sight(ui, asked, &scroll, &spots, room.height());
            } else {
                self.scroll_by_key(ui, &scroll, whole - room.height());
            }
            scroll.show(ui, |ui| {
                let all = ui.allocate(vec2(room.width(), whole));
                self.show_spots(ui, asked, all.min, &spots, all.width(), done);
            });
        });
        whole
    }

    /// Where all rows stand below each other, from the corner of the first one, and how high that is.
    fn places(&self, ui: &mut Ui, page: &Page, width: f32) -> (Vec<Spot>, f32) {
        let (mut spots, mut top, mut group): (Vec<Spot>, f32, &str) = (Vec::new(), 0.0, "");
        let is_cards = matches!(page.way, Way::Facts | Way::Doors) && !page.is_table();
        // The first card of a row that waits for the one beside it.
        let mut half: Option<f32> = None;
        // Without another one it takes the whole width.
        let close = |spots: &mut Vec<Spot>, half: &mut Option<f32>, top: &mut f32| {
            if let (Some(high), Some(last)) = (half.take(), spots.last_mut()) {
                last.place = rect(0.0, *top, width, high);
                *top += high + BETWEEN;
            }
        };
        for (index, row) in page.rows.iter().enumerate() {
            if row.group != group || index == 0 {
                close(&mut spots, &mut half, &mut top);
                if index > 0 {
                    top += if is_cards { 4.0 } else { 12.0 };
                }
                group = &row.group;
                if !group.is_empty() {
                    let place = rect(0.0, top, width, LABEL);
                    spots.push(Spot { index, is_label: true, place, is_first: true });
                    top += LABEL;
                }
            }
            // A few doors stand below each other.
            let is_alone = page.way == Way::Doors && page.rows.len() < 4;
            let high = match page.way {
                Way::Doors => {
                    self.door_parts(ui, row, if is_alone { width } else { (width - BETWEEN) / 2.0 }).high
                }
                Way::Facts if page.is_table() => self.cell_height(ui, row, width),
                way => self.row_height(ui, way, row, width),
            };
            if !is_cards {
                let is_first = index == 0 || page.rows[index - 1].group != *group;
                let place = rect(0.0, top, width, high);
                spots.push(Spot { index, is_label: false, place, is_first });
                top += high;
                continue;
            }
            if page.way == Way::Facts && is_wide(row) {
                close(&mut spots, &mut half, &mut top);
                let place = rect(0.0, top, width, high);
                spots.push(Spot { index, is_label: false, place, is_first: true });
                top += high + BETWEEN;
                continue;
            }
            let wide = (width - BETWEEN) / 2.0;
            if is_alone {
                spots.push(Spot {
                    index,
                    is_label: false,
                    place: rect(0.0, top, width, high),
                    is_first: true,
                });
                top += high + BETWEEN;
                continue;
            }
            let left = if half.is_some() { wide + BETWEEN } else { 0.0 };
            // Both are as high as the higher one.
            let high = half.unwrap_or(high).max(high);
            if let Some(before) = spots.last_mut().filter(|_| half.is_some()) {
                before.place = rect(0.0, top, wide, high);
            }
            let place = rect(left, top, wide, high);
            spots.push(Spot { index, is_label: false, place, is_first: true });
            half = if half.is_some() {
                top += high + BETWEEN;
                None
            } else {
                Some(high)
            };
        }
        close(&mut spots, &mut half, &mut top);
        (spots, if is_cards { top - BETWEEN } else { top })
    }

    fn row_height(&self, ui: &mut Ui, way: Way, row: &Row, width: f32) -> f32 {
        let quiet = TextStyle::new(12.5);
        match way {
            Way::Doors => self.door_parts(ui, row, width).high,
            Way::Facts if is_wide(row) => {
                let side = if row.action.is_empty() { 0.0 } else { self.action_width(ui, row) + 12.0 };
                let text = self.lines(ui, Rect::ZERO, 0.0, width - 74.0 - side, &row.text, quiet, None, None);
                (24.0 + 20.0 + text).max(62.0)
            }
            Way::Facts => {
                let wide = (width - BETWEEN) / 2.0 - FACT - 16.0;
                let text = self.lines(ui, Rect::ZERO, 0.0, wide, &row.text, quiet, None, None);
                (42.0 + text.max(20.0)).min(100.0) + if row.share.is_some() { 12.0 } else { 0.0 }
            }
            Way::One | Way::Several if row.text.is_empty() => 46.0,
            Way::One | Way::Several => 60.0,
        }
    }

    fn cell_height(&self, ui: &mut Ui, row: &Row, width: f32) -> f32 {
        let texts = [(&row.name, cell_name()), (&row.now, cell_text()), (&row.value, cell_text())];
        let highs = columns(width)
            .into_iter()
            .zip(texts)
            .map(|((_, wide), (text, style))| self.lines(ui, Rect::ZERO, 0.0, wide, text, style, None, None));
        highs.fold(0.0_f32, f32::max).max(CELL - 24.0) + 24.0
    }

    /// How the texts of a door divide its room. A long name or text goes on in a second line.
    fn door_parts(&self, ui: &mut Ui, row: &Row, width: f32) -> Door {
        let value =
            if row.value.is_empty() { 0.0 } else { width_of(ui, &row.value, &door_value(), 120.0) + 20.0 };
        let wide = width - 62.0 - 14.0 - if value > 0.0 { value + 8.0 } else { 0.0 };
        let name = self.lines(ui, Rect::ZERO, 0.0, wide, &row.name, door_name(), None, None);
        let text = self.lines(ui, Rect::ZERO, 0.0, wide, &row.text, door_text(), None, None);
        let whole = name + text;
        Door { value, wide, name, whole, high: (whole + 24.0).max(66.0) }
    }

    fn action_width(&self, ui: &mut Ui, row: &Row) -> f32 {
        width_of(ui, &row.action, &TextStyle::new(13.0).weight(Weight::Semibold), 220.0) + 30.0
    }

    fn show_spots(
        &self,
        ui: &mut Ui,
        asked: &mut Asked,
        corner: Vec2,
        spots: &[Spot],
        width: f32,
        done: &mut Option<Done>,
    ) {
        let all = rect(corner.x, corner.y, width, 0.0);
        let seen = ui.clip();
        // All rows of a group stand on one ground.
        if matches!(asked.page.way, Way::One | Way::Several) || asked.page.is_table() {
            for rows in spots.split(|spot| spot.is_label) {
                let ([first, ..], Some(last)) = (rows, rows.last()) else { continue };
                for part in rows.chunk_by(|_, next| !next.is_first) {
                    let (top, end) = (part[0].place.min.y, part[part.len() - 1].place.max.y);
                    let ground =
                        rect(corner.x + first.place.min.x, corner.y + top, last.place.width(), end - top);
                    let color = ui.surface.fill().fade(0.55);
                    ui.painter().fill(self.turn(all, ground), 14.0, color);
                }
            }
        }
        for spot in spots {
            let place = rect(
                corner.x + spot.place.min.x,
                corner.y + spot.place.min.y,
                spot.place.width(),
                spot.place.height(),
            );
            let place = self.turn(all, place);
            // Of a long list only what can be seen is drawn.
            if place.max.y < seen.min.y - 80.0 || place.min.y > seen.max.y + 80.0 {
                continue;
            }
            if spot.is_label {
                let quiet = ui.surface.secondary();
                let bold = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);
                let text = rect(place.min.x + 4.0, place.min.y, place.width() - 8.0, LABEL - 4.0);
                self.write(ui, text, &asked.page.rows[spot.index].group, bold, quiet);
                continue;
            }
            match asked.page.way {
                Way::Facts if asked.page.is_table() => self.show_change(ui, asked, place, spot),
                Way::Facts => self.show_fact(ui, asked, place, spot.index, done),
                Way::Doors => self.show_door(ui, asked, place, spot.index, done),
                Way::One | Way::Several => self.show_option(ui, asked, place, spot, done),
            }
        }
    }

    /// What something is now and what it will be, in the three columns of a table.
    fn show_change(&self, ui: &mut Ui, asked: &Asked, place: Rect, own: &Spot) {
        let row = &asked.page.rows[own.index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        if !own.is_first {
            let line = ui.surface.separator();
            let (from, to) = (vec2(place.min.x + 14.0, place.min.y), vec2(place.max.x - 14.0, place.min.y));
            ui.painter().line(from, to, 1.0, line);
        }
        let sign = self.turn(place, rect(place.min.x + 16.0, place.center().y - 14.0, 28.0, 28.0));
        self.show_sign(ui, sign, row);
        let texts = [
            (&row.name, cell_name(), color),
            (&row.now, cell_text(), quiet),
            (&row.value, cell_text().weight(Weight::Medium), color),
        ];
        for ((left, wide), (text, style, ink)) in columns(place.width()).into_iter().zip(texts) {
            let high = self.lines(ui, Rect::ZERO, 0.0, wide, text, style, None, None);
            let top = place.center().y - high / 2.0;
            let cell = self.turn(place, rect(place.min.x + left, top, wide, high));
            self.lines(ui, cell, top, wide, text, style, Some(ink), None);
        }
    }

    /// How one thing stands.
    fn show_fact(&self, ui: &mut Ui, asked: &Asked, place: Rect, index: usize, done: &mut Option<Done>) {
        let row = &asked.page.rows[index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let ground = match row.mark {
            Mark::Care | Mark::Bad => tone(ui, row.mark).fade(0.12),
            _ => ui.surface.fill().fade(0.55),
        };
        ui.painter().fill(place, 14.0, ground);
        let bold = TextStyle::new(13.5).weight(Weight::Semibold).max_lines(1);
        let small = TextStyle::new(12.5);
        let start = if row.icon.is_empty() { 16.0 } else { FACT };
        if is_wide(row) {
            let high = if row.icon.is_empty() { 0.0 } else { 32.0 };
            let sign = self.turn(place, rect(place.min.x + 14.0, place.min.y + 14.0, high, high));
            self.show_sign(ui, sign, row);
            let side = if row.action.is_empty() { 0.0 } else { self.action_width(ui, row) + 12.0 };
            let wide = place.width() - 74.0 - side;
            let inner = self.turn(place, rect(place.min.x + start, place.min.y + 11.0, wide, 20.0));
            self.write(ui, inner, &row.name, bold, color);
            let text = rect(inner.min.x, inner.min.y, wide, 0.0);
            self.lines(ui, text, inner.max.y + 2.0, wide, &row.text, small, Some(quiet), None);
            if side > 0.0 {
                let button = rect(place.max.x - side - 2.0, place.center().y - 17.0, side - 12.0, 34.0);
                let (r, ink) = tile(ui, ("action", index), self.turn(place, button), true);
                let style = TextStyle::new(13.0).weight(Weight::Semibold).max_lines(1);
                write(ui, r.rect.shrink(3.0), &row.action, style, ink, 0.5);
                if r.clicked {
                    *done = Some(Done::Answer(asked.row(index)));
                }
            }
            return;
        }
        let sign = self.turn(place, rect(place.min.x + 14.0, place.min.y + 15.0, 32.0, 32.0));
        self.show_sign(ui, sign, row);
        let room = rect(place.min.x + start, place.min.y + 11.0, place.width() - start - 16.0, 20.0);
        let value = width_of(ui, &row.value, &small, room.width() * 0.6);
        let name = rect(room.min.x, room.min.y, room.width() - value - 8.0, 20.0);
        self.write(ui, self.turn(place, name), &row.name, bold, color);
        let end = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, self.turn(place, room), &row.value, small.max_lines(1), color, end);
        let text = self.turn(place, rect(room.min.x, room.max.y, room.width(), 0.0));
        self.lines(
            ui,
            text,
            room.max.y + 2.0,
            room.width(),
            &row.text,
            small.max_lines(3),
            Some(quiet),
            None,
        );
        if let Some(share) = row.share {
            let bar = self.turn(place, rect(room.min.x, place.max.y - 18.0, room.width(), 6.0));
            self.show_share(ui, bar, share, row.mark);
        }
    }

    fn show_share(&self, ui: &mut Ui, bar: Rect, share: u8, mark: Mark) {
        let ground = ui.surface.strong_fill();
        ui.painter().fill(bar, 3.0, ground);
        let color = if matches!(mark, Mark::Care | Mark::Bad) { tone(ui, mark) } else { ui.ctx.theme.accent };
        let part = f32::from(share.min(100)) / 100.0;
        let full = rect(bar.min.x, bar.min.y, (bar.width() * part).max(bar.height()), bar.height());
        ui.painter().fill(self.turn(bar, full), 3.0, color);
    }

    /// The picture of a row, with a small sign at its corner that says how it stands.
    fn show_sign(&self, ui: &mut Ui, place: Rect, row: &Row) {
        if row.icon.is_empty() {
            return;
        }
        show_drawing(ui, place, &row.icon);
        if row.mark != Mark::None {
            let small = rect(place.max.x - 11.0, place.max.y - 11.0, 15.0, 15.0);
            show_mark(ui, self.turn(place, small), row.mark);
        }
    }

    /// The way to something else.
    fn show_door(&self, ui: &mut Ui, asked: &Asked, place: Rect, index: usize, done: &mut Option<Done>) {
        let row = &asked.page.rows[index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let ground = ui.surface.fill().fade(0.55);
        ui.painter().fill(place, 14.0, ground);
        let r = spot(ui, ("door", index), place, false);
        let sign = self.turn(place, rect(place.min.x + 14.0, place.center().y - 18.0, 36.0, 36.0));
        show_drawing(ui, sign, &row.icon);
        // Whether it is on, or what else is so, at the end.
        let Door { value, wide, name, whole, .. } = self.door_parts(ui, row, place.width());
        if value > 0.0 {
            let chip = rect(place.max.x - value - 14.0, place.center().y - 12.0, value, 24.0);
            let chip = self.turn(place, chip);
            let ground =
                if row.mark == Mark::None { ui.surface.strong_fill() } else { tone(ui, row.mark).fade(0.2) };
            ui.painter().fill(chip, 12.0, ground);
            write(ui, chip, &row.value, door_value(), color, 0.5);
        }
        let top = place.center().y - whole / 2.0;
        let room = self.turn(place, rect(place.min.x + 62.0, top, wide, whole));
        self.lines(ui, room, top, wide, &row.name, door_name(), Some(color), None);
        self.lines(ui, room, top + name, wide, &row.text, door_text(), Some(quiet), None);
        if r.clicked {
            *done = Some(Done::Answer(asked.row(index)));
        }
    }

    /// One of several that can be chosen or ticked.
    fn show_option(&self, ui: &mut Ui, asked: &mut Asked, place: Rect, own: &Spot, done: &mut Option<Done>) {
        let index = own.index;
        let row = &asked.page.rows[index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        if !own.is_first {
            let line = ui.surface.separator();
            let (from, to) = (vec2(place.min.x + 14.0, place.min.y), vec2(place.max.x - 14.0, place.min.y));
            ui.painter().line(from, to, 1.0, line);
        }
        let inside = place.shrink(3.0);
        let is_several = asked.page.way == Way::Several;
        let is_on = if is_several { asked.ticks[index] } else { asked.chosen == index };
        if is_on && !is_several {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(inside, 11.0, accent.fade(0.2));
            let bar = rect(inside.min.x + 3.0, inside.center().y - 9.0, 3.0, 18.0);
            ui.painter().fill(self.turn(inside, bar), 1.5, accent);
        }
        let r = spot(ui, ("choice", index), inside, false);
        let mut start = place.min.x + 16.0;
        if is_several {
            let tick = self.turn(place, rect(start, place.center().y - 10.0, 20.0, 20.0));
            show_tick(ui, tick, is_on);
            start += 32.0;
        }
        if !row.icon.is_empty() {
            let sign = self.turn(place, rect(start, place.center().y - 15.0, 30.0, 30.0));
            self.show_sign(ui, sign, row);
            start += 42.0;
        }
        let small = TextStyle::new(12.5).max_lines(1);
        let room = rect(start, place.min.y, place.max.x - 16.0 - start, place.height());
        let value =
            if row.value.is_empty() { 0.0 } else { width_of(ui, &row.value, &small, room.width() * 0.45) };
        let wide = room.width() - if value > 0.0 { value + 12.0 } else { 0.0 };
        let bold = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);
        let line = |top: f32, high: f32| self.turn(place, rect(start, place.min.y + top, wide, high));
        if row.text.is_empty() {
            self.write(ui, line(0.0, place.height()), &row.name, bold, color);
        } else {
            self.write(ui, line(10.0, 21.0), &row.name, bold, color);
            self.write(ui, line(31.0, 19.0), &row.text, small, quiet);
        }
        let end = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, self.turn(place, room), &row.value, small, quiet, end);
        if r.clicked && is_several {
            asked.ticks[index] = !asked.ticks[index];
        } else if r.clicked {
            asked.chosen = index;
        }
        if r.double_clicked && !is_several && !asked.page.yes.is_empty() {
            *done = Some(Done::Answer(asked.answer("yes")));
        }
    }

    /// What is in the file of the chosen row, beside the one of today.
    fn show_file(&mut self, ui: &mut Ui, asked: &mut Asked, room: Rect) {
        let index = asked.chosen;
        let Some(row) = asked.page.rows.get(index) else { return };
        if asked.look.as_ref().is_none_or(|(known, _)| *known != index) {
            asked.look = Some((index, None));
            let (file, today) = (PathBuf::from(&row.file), PathBuf::from(&asked.page.beside));
            let (id, number) = (index, asked.number);
            let work = move || compare::look(&file, Some(&today));
            self.worker.ask("page", work, move |shell, look| {
                if let Some(first) = shell.pages.all.iter_mut().find(|known| known.number == number)
                    && first.look.as_ref().is_some_and(|(known, _)| *known == id)
                {
                    first.look = Some((id, Some(look)));
                }
            });
        }
        let ground = ui.surface.fill().fade(0.55);
        ui.painter().fill(room, 14.0, ground);
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let inner = room.shrink(16.0);
        let bold = TextStyle::new(13.5).weight(Weight::Semibold).max_lines(1);
        let head = rect(inner.min.x, inner.min.y - 2.0, inner.width(), 22.0);
        let Some((_, Some(look))) = &asked.look else { return };
        // What is more and what is less, at the end of the line.
        let mut wide = head.width();
        let note = match look {
            Look::Lines(_, 0, 0) | Look::Picture(..) | Look::Nothing => Vec::new(),
            Look::Lines(_, more, less) => {
                let theme = &ui.ctx.theme;
                vec![(format!("+{more}"), theme.success), (format!("\u{2212}{less}"), theme.danger)]
            }
            Look::Same(_) => vec![(self.say(Word::SameAsNow).to_string(), ui.ctx.theme.success)],
        };
        for (text, tone) in note.iter().rev() {
            let style = TextStyle::new(12.0).weight(Weight::Bold).max_lines(1);
            let width = width_of(ui, text, &style, 220.0) + 18.0;
            let chip = self.turn(head, rect(head.min.x + wide - width, head.min.y, width, 22.0));
            ui.painter().fill(chip, 11.0, tone.fade(0.18));
            write(ui, chip, text, style, color, 0.5);
            wide -= width + 6.0;
        }
        let name = self.turn(head, rect(head.min.x, head.min.y, wide - 6.0, 22.0));
        self.write(ui, name, &row.name, bold, color);
        let body = rect(inner.min.x, head.max.y + 12.0, inner.width(), inner.max.y - head.max.y - 12.0);
        match look {
            Look::Nothing => self.show_nothing(ui, body, row, quiet),
            Look::Picture(width, height, pixels) => {
                match only_image(ui, (asked.number, index), || (*width, *height, pixels.clone())) {
                    Some(image) => {
                        let size = vec2(*width as f32, *height as f32);
                        let scale = (body.width() / size.x).min(body.height() / size.y).min(1.0);
                        let (wide, high) = (size.x * scale, size.y * scale);
                        let corner = body.center() - vec2(wide, high) * 0.5;
                        ui.painter().image(rect(corner.x, corner.y, wide, high), 8.0, image);
                    }
                    None => self.show_nothing(ui, body, row, quiet),
                }
            }
            Look::Lines(lines, ..) | Look::Same(lines) => {
                ui.at(Id::new(("file", index)), body, |ui| show_text(ui, lines, body));
            }
        }
    }

    fn show_nothing(&self, ui: &mut Ui, body: Rect, row: &Row, quiet: Color) {
        let place = rect(body.center().x - 32.0, body.center().y - 60.0, 64.0, 64.0);
        show_drawing(ui, place, &row.icon);
        let line = rect(body.min.x, place.max.y + 10.0, body.width(), 40.0);
        write(ui, line, self.say(Word::NoPreview), TextStyle::new(13.0).max_lines(2), quiet, 0.5);
    }
}

/// The arrow keys can go to a row that is not seen.
fn keep_in_sight(ui: &mut Ui, asked: &Asked, scroll: &Scroll, spots: &[Spot], room: f32) {
    let id = Id::new(("in sight", asked.number));
    if ui.ctx.try_get::<usize>(id) == Some(asked.chosen) {
        return;
    }
    ui.ctx.set(id, asked.chosen);
    let Some(spot) = spots.iter().find(|spot| !spot.is_label && spot.index == asked.chosen) else { return };
    let now = scroll.offset(ui).y;
    // The label of the group stands above the first one.
    let above = if spot.is_first { spot.place.min.y - LABEL } else { spot.place.min.y };
    let wanted = now.min(above.max(0.0)).max(spot.place.max.y - room);
    if wanted != now {
        scroll.scroll_to(ui, vec2(0.0, wanted));
    }
}

/// The picture of the chosen file. The view keeps only one of them in its memory.
fn only_image(
    ui: &mut Ui,
    wanted: (u64, usize),
    pixels: impl FnOnce() -> (u32, u32, Vec<u8>),
) -> Option<ImageId> {
    let id = Id::new("picture of a file");
    let known = ui.ctx.try_get::<(ImageId, (u64, usize))>(id);
    if let Some((image, _)) = known.filter(|(_, shown)| *shown == wanted) {
        return Some(image);
    }
    let (width, height, pixels) = pixels();
    if let Some((image, _)) = known {
        ui.ctx.remove_image(image);
    }
    let image = ui.ctx.add_image(width, height, pixels)?;
    ui.ctx.set(id, (image, wanted));
    Some(image)
}

fn show_tick(ui: &mut Ui, place: Rect, is_on: bool) {
    let accent = ui.ctx.theme.accent;
    if is_on {
        ui.painter().fill(place, 6.0, accent);
        ui.painter().icon(place.center(), 14.0, icons::CHECK, accent.contrasting());
    } else {
        let edge = ui.surface.secondary();
        ui.painter().stroke(place, 6.0, 1.5, edge);
    }
}

/// The lines of a file from left to right, as they are written there. Those that are different stand on
/// a ground of their color, with a sign before them.
fn show_text(ui: &mut Ui, lines: &[(Side, String)], body: Rect) {
    const LINE: f32 = 19.0;
    let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
    let (more, less) = (ui.ctx.theme.success, ui.ctx.theme.danger);
    let whole = lines.len() as f32 * LINE;
    Scroll::vertical().height(body.height()).show(ui, |ui| {
        let all = ui.allocate(vec2(body.width(), whole.max(1.0)));
        let seen = ui.clip();
        let mut style = TextStyle::new(12.0).max_lines(1);
        style.monospace = true;
        for (index, (side, line)) in lines.iter().enumerate() {
            let place = rect(all.min.x, all.min.y + LINE * index as f32, all.width() - 12.0, LINE);
            if place.max.y < seen.min.y || place.min.y > seen.max.y {
                continue;
            }
            let (sign, tone) = match side {
                Side::Both => ("", None),
                Side::Here => ("+", Some(more)),
                Side::Today => ("\u{2212}", Some(less)),
                Side::Gap => ("\u{22EF}", None),
            };
            if let Some(tone) = tone {
                ui.painter().fill(place, 4.0, tone.fade(0.16));
            }
            let ink = if *side == Side::Both { color } else { tone.map_or(quiet, |_| color) };
            write(ui, rect(place.min.x + 4.0, place.min.y, 14.0, LINE), sign, style, quiet, 0.5);
            let text = rect(place.min.x + 24.0, place.min.y, place.width() - 28.0, LINE);
            write(ui, text, line, style, ink, 0.0);
        }
    });
}
