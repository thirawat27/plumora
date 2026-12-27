//! The rows of a page: how things are, what can be chosen, and what is in a file.

use super::*;

pub(super) const LABEL: f32 = 28.0;
/// Between two cards.
const BETWEEN: f32 = 10.0;
/// How high a page with files is, whatever is in them.
const FILES: f32 = 470.0;
/// How wide the list beside a file is.
const LIST: f32 = 340.0;

/// How narrow the column of a group of doors may be.
const NARROWEST: f32 = 280.0;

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
    /// How wide the sign with the value is, and how far its middle is below that of the door.
    value: f32,
    below: f32,
    /// How wide the name and the text may be.
    wide: [f32; 2],
    /// How high the name is, both texts, and the door.
    name: f32,
    whole: f32,
    high: f32,
}

fn door_name() -> TextStyle {
    TextStyle::new(13.5).weight(Weight::Semibold).max_lines(3)
}

fn door_text() -> TextStyle {
    TextStyle::new(12.5).max_lines(3)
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

/// In which column each group stands. They keep their order, and the longest column is as short as it can be.
fn columns_of(groups: usize, count: usize, high: impl Fn(&[usize]) -> f32) -> Vec<usize> {
    let mut best = vec![0; groups];
    let mut least = high(&best);
    let mut now = best.clone();
    // The next way to go on: a group later in the row begins a new column.
    while let Some(at) = (1..groups).rev().find(|at| now[*at] == now[at - 1] && now[*at] + 1 < count) {
        let column = now[at] + 1;
        now[at..].fill(column);
        let high = high(&now);
        if high < least - 0.5 {
            (best, least) = (now.clone(), high);
        }
    }
    best
}

fn door_value() -> TextStyle {
    TextStyle::new(12.0).weight(Weight::Medium).max_lines(1)
}

/// A row that takes the whole width: it needs somebody, or says much.
fn is_wide(page: &Page, row: &Row) -> bool {
    is_alone(page)
        || !row.action.is_empty()
        || matches!(row.mark, Mark::Care | Mark::Bad)
        || row.text.chars().count() > 120
}

/// The bar that says how full something is, with the space above it.
fn share_height(row: &Row) -> f32 {
    if row.share.is_some() { 12.0 } else { 0.0 }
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
            let scroll = Scroll::vertical();
            if asked.page.way == Way::Doors {
                // The arrows go from door to door.
            } else if asked.page.way == Way::One {
                keep_in_sight(ui, asked, &scroll, &spots, room.height());
            } else {
                self.scroll_by_key(ui, &scroll, whole - room.height());
            }
            roll(ui, &scroll, room.height(), |ui| {
                let all = ui.allocate(vec2(room.width(), whole));
                self.show_spots(ui, asked, all.min, &spots, all.width(), done);
            });
        });
        whole
    }

    /// Where all rows stand below each other, from the corner of the first one, and how high that is.
    fn places(&self, ui: &mut Ui, page: &Page, width: f32) -> (Vec<Spot>, f32) {
        if page.way == Way::Doors && groups(page) > 2 {
            return self.places_of_groups(ui, page, width);
        }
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
            let is_alone = is_alone(page);
            let high = match page.way {
                Way::Doors => {
                    self.door_parts(ui, row, if is_alone { width } else { (width - BETWEEN) / 2.0 }).high
                }
                Way::Facts if page.is_table() => self.cell_height(ui, row, width),
                _ => self.row_height(ui, page, row, width),
            };
            if !is_cards {
                let is_first = index == 0 || page.rows[index - 1].group != *group;
                let place = rect(0.0, top, width, high);
                spots.push(Spot { index, is_label: false, place, is_first });
                top += high;
                continue;
            }
            if page.way == Way::Facts && is_wide(page, row) {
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

    /// Doors in several groups: each group stands below the one before it or begins the next column, so that
    /// all of them are seen at once.
    fn places_of_groups(&self, ui: &mut Ui, page: &Page, width: f32) -> (Vec<Spot>, f32) {
        let groups: Vec<&[Row]> = page.rows.chunk_by(|row, next| row.group == next.group).collect();
        let count = ((width + GAP) / (NARROWEST + GAP)).floor().clamp(1.0, groups.len() as f32);
        let wide = (width + GAP) / count - GAP;
        let doors: Vec<f32> = page.rows.iter().map(|row| self.door_parts(ui, row, wide).high).collect();
        let highest = doors.iter().copied().fold(0.0, f32::max);
        let of_column = |columns: &[usize], doors: &[f32]| {
            let mut ends = vec![-GAP; count as usize];
            let mut index = 0;
            for (rows, column) in groups.iter().zip(columns) {
                let label = if rows[0].group.is_empty() { 0.0 } else { LABEL };
                let high: f32 = doors[index..index + rows.len()].iter().map(|high| high + BETWEEN).sum();
                ends[*column] += GAP + label + high - BETWEEN;
                index += rows.len();
            }
            ends.into_iter().fold(0.0, f32::max)
        };
        // All doors are equally high where there is room for that, below the title and the text.
        let room = self.highest_page() - if page.text.is_empty() { 54.0 } else { 84.0 };
        let even = vec![highest; doors.len()];
        let mut columns = columns_of(groups.len(), count as usize, |columns| of_column(columns, &even));
        let is_even = of_column(&columns, &even) <= room;
        let doors = if is_even { even } else { doors };
        if !is_even {
            columns = columns_of(groups.len(), count as usize, |columns| of_column(columns, &doors));
        }
        let (mut spots, mut index) = (Vec::new(), 0);
        let mut ends = vec![-GAP; count as usize];
        for (rows, column) in groups.iter().zip(columns) {
            let (left, end) = ((wide + GAP) * column as f32, &mut ends[column]);
            *end += GAP;
            if !rows[0].group.is_empty() {
                let place = rect(left, *end, wide, LABEL);
                spots.push(Spot { index, is_label: true, place, is_first: true });
                *end += LABEL;
            }
            for _ in *rows {
                let place = rect(left, *end, wide, doors[index]);
                spots.push(Spot { index, is_label: false, place, is_first: true });
                *end += doors[index] + BETWEEN;
                index += 1;
            }
            *end -= BETWEEN;
        }
        (spots, ends.into_iter().fold(0.0, f32::max))
    }

    fn row_height(&self, ui: &mut Ui, page: &Page, row: &Row, width: f32) -> f32 {
        let quiet = TextStyle::new(12.5);
        match page.way {
            Way::Doors => self.door_parts(ui, row, width).high,
            Way::Facts if is_wide(page, row) => {
                let side = if row.action.is_empty() { 0.0 } else { self.action_width(ui, row) + 12.0 };
                let text = self.lines(ui, Rect::ZERO, 0.0, width - 74.0 - side, &row.text, quiet, None, None);
                (24.0 + if row.name.is_empty() { 2.0 } else { 20.0 } + text).max(62.0) + share_height(row)
            }
            Way::Facts => {
                let wide = (width - BETWEEN) / 2.0 - FACT - 16.0;
                let text = self.lines(ui, Rect::ZERO, 0.0, wide, &row.text, quiet, None, None);
                (42.0 + text.max(20.0)).min(100.0) + share_height(row)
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

    /// How the texts of a door divide its room. A long name or text goes on in a second line. Where they need
    /// more than that beside the sign with the value, only the text stands beside it.
    fn door_parts(&self, ui: &mut Ui, row: &Row, width: f32) -> Door {
        let value =
            if row.value.is_empty() { 0.0 } else { width_of(ui, &row.value, &door_value(), 120.0) + 20.0 };
        let full = width - 62.0 - 14.0;
        let beside = full - if value > 0.0 { value + 8.0 } else { 0.0 };
        let mut high = |wide: f32, text: &str, style: TextStyle| {
            self.lines(ui, Rect::ZERO, 0.0, wide, text, style, None, None)
        };
        let is_short = high(beside, &row.name, door_name())
            <= high(beside, &row.name, door_name().max_lines(2))
            && high(beside, &row.text, door_text()) <= high(beside, &row.text, door_text().max_lines(2));
        let wide = [if is_short { beside } else { full }, beside];
        let name = high(wide[0], &row.name, door_name());
        let whole = name + high(wide[1], &row.text, door_text());
        let below = if is_short { 0.0 } else { name / 2.0 };
        Door { value, below, wide, name, whole, high: (whole + 24.0).max(66.0) }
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
        let mut doors = Vec::new();
        for spot in spots {
            let place = rect(
                corner.x + spot.place.min.x,
                corner.y + spot.place.min.y,
                spot.place.width(),
                spot.place.height(),
            );
            let place = self.turn(all, place);
            // Of a long list only what can be seen is drawn. The keyboard can go only to what is drawn, so
            // the cards, of which there are few, are always there.
            if (spots.len() > 60 || matches!(asked.page.way, Way::One | Way::Several))
                && (place.max.y < seen.min.y - 80.0 || place.min.y > seen.max.y + 80.0)
            {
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
                Way::Doors => doors.push((self.show_door(ui, asked, place, spot.index, done), place)),
                Way::One | Way::Several => self.show_option(ui, asked, place, spot, done),
            }
        }
        follow_arrows(ui, &doors);
    }

    /// What something is now and what it will be, in the three columns of a table.
    fn show_change(&self, ui: &mut Ui, asked: &Asked, place: Rect, own: &Spot) {
        let row = &asked.page.rows[own.index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        passage(ui, own.index, place);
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
        passage(ui, index, place);
        let bold = TextStyle::new(13.5).weight(Weight::Semibold).max_lines(1);
        let small = TextStyle::new(12.5);
        let start = if row.icon.is_empty() { 16.0 } else { FACT };
        if is_wide(&asked.page, row) {
            let high = if row.icon.is_empty() { 0.0 } else { 32.0 };
            let sign = self.turn(place, rect(place.min.x + 14.0, place.min.y + 14.0, high, high));
            self.show_sign(ui, sign, row);
            let side = if row.action.is_empty() { 0.0 } else { self.action_width(ui, row) + 12.0 };
            let wide = place.width() - 74.0 - side;
            // A name alone stands in the middle.
            let above = if row.text.is_empty() && row.share.is_none() { 21.0 } else { 11.0 };
            let line = rect(place.min.x + start, place.min.y + above, wide, 20.0);
            let value = if side > 0.0 { 0.0 } else { self.show_value(ui, place, line, row) };
            let name = rect(line.min.x, line.min.y, wide - value, 20.0);
            self.write(ui, self.turn(place, name), &row.name, bold, color);
            let text = self.turn(place, rect(line.min.x, line.min.y, wide, 0.0));
            if row.name.is_empty() {
                // The text stands for itself, in the middle beside the picture.
                let high = self.lines(ui, Rect::ZERO, 0.0, wide, &row.text, small, None, None);
                let top = place.center().y - high / 2.0;
                self.lines(ui, text, top, wide, &row.text, small, Some(color), None);
            } else {
                self.lines(ui, text, line.max.y + 2.0, wide, &row.text, small, Some(quiet), None);
            }
            if let Some(share) = row.share {
                let bar = rect(line.min.x, place.max.y - 18.0, wide, 6.0);
                self.show_share(ui, self.turn(place, bar), share, row.mark);
            }
            if side > 0.0 {
                let button = rect(place.max.x - side - 2.0, place.center().y - 17.0, side - 12.0, 34.0);
                let (r, ink) = tile(ui, ("action", index), self.turn(place, button), true);
                let name = [row.action.as_str(), &row.name].join(" ");
                named(ui, &r, name.trim());
                let style = TextStyle::new(13.0).weight(Weight::Semibold).max_lines(1);
                label(ui, r.rect.shrink(3.0), &row.action, style, ink, 0.5);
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

    /// What stands at the end of a row, after what it is now if that changes. Returns how wide it is.
    fn show_value(&self, ui: &mut Ui, place: Rect, line: Rect, row: &Row) -> f32 {
        if row.value.is_empty() {
            return 0.0;
        }
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let small = TextStyle::new(13.0).max_lines(1);
        let bold = small.weight(Weight::Semibold);
        let most = line.width() * if row.now.is_empty() { 0.6 } else { 0.32 };
        let value = width_of(ui, &row.value, &bold, most);
        let after = rect(line.max.x - value, line.min.y, value, line.height());
        self.write(ui, self.turn(place, after), &row.value, bold, color);
        if row.now.is_empty() {
            return value + 12.0;
        }
        let arrow = rect(after.min.x - 28.0, line.min.y, 28.0, line.height());
        let icon = if self.language.starts_right() { icons::ARROW_LEFT } else { icons::ARROW_RIGHT };
        ui.painter().icon(self.turn(place, arrow).center(), 15.0, icon, quiet);
        let now = width_of(ui, &row.now, &small, most);
        let before = rect(arrow.min.x - now, line.min.y, now, line.height());
        self.write(ui, self.turn(place, before), &row.now, small, quiet);
        line.max.x - before.min.x + 12.0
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
    fn show_door(
        &self,
        ui: &mut Ui,
        asked: &Asked,
        place: Rect,
        index: usize,
        done: &mut Option<Done>,
    ) -> Id {
        let row = &asked.page.rows[index];
        let (color, quiet) = (ui.surface.text(), ui.surface.secondary());
        let ground = ui.surface.fill().fade(0.55);
        ui.painter().fill(place, 14.0, ground);
        let r = spot(ui, ("door", index), place, false);
        let sign = self.turn(place, rect(place.min.x + 14.0, place.center().y - 18.0, 36.0, 36.0));
        show_drawing(ui, sign, &row.icon);
        // Whether it is on, or what else is so, at the end.
        let Door { value, below, wide, name, whole, .. } = self.door_parts(ui, row, place.width());
        if value > 0.0 {
            let chip = rect(place.max.x - value - 14.0, place.center().y + below - 12.0, value, 24.0);
            let chip = self.turn(place, chip);
            let ground =
                if row.mark == Mark::None { ui.surface.strong_fill() } else { tone(ui, row.mark).fade(0.2) };
            ui.painter().fill(chip, 12.0, ground);
            label(ui, chip, &row.value, door_value(), color, 0.5);
        }
        let top = place.center().y - whole / 2.0;
        let texts = [(&row.name, door_name(), color), (&row.text, door_text(), quiet)];
        for (index, (text, style, ink)) in texts.into_iter().enumerate() {
            let room = self.turn(place, rect(place.min.x + 62.0, top, wide[index], whole));
            let top = top + if index == 0 { 0.0 } else { name };
            self.lines(ui, room, top, wide[index], text, style, Some(ink), None);
        }
        if r.clicked {
            *done = Some(Done::Answer(asked.row(index)));
        }
        r.id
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
        is_a(ui, &r, if is_several { Role::CheckBox } else { Role::Radio }, |node| {
            if is_several { node.toggled(is_on) } else { node.selected(is_on) }
        });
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
        let mut end = head.max.y + 12.0;
        if note.len() == 2 {
            end = self.show_legend(ui, rect(inner.min.x, head.max.y + 6.0, inner.width(), 18.0), quiet);
        }
        let body = rect(inner.min.x, end, inner.width(), inner.max.y - end);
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

    /// What the two colors in a file mean. Returns where the file begins.
    fn show_legend(&self, ui: &mut Ui, line: Rect, quiet: Color) -> f32 {
        let (more, less) = (ui.ctx.theme.success, ui.ctx.theme.danger);
        let style = TextStyle::new(12.0).max_lines(1);
        let mut left = line.min.x;
        for (sign, word, tone) in [("+", Word::OnlyThen, more), ("\u{2212}", Word::OnlyNow, less)] {
            let mark = self.turn(line, rect(left, line.min.y + 1.0, 16.0, 16.0));
            ui.painter().fill(mark, 4.0, tone.fade(0.24));
            write(ui, mark, sign, style, quiet, 0.5);
            let most = line.width() / 2.0 - 30.0;
            let wide = width_of(ui, self.say(word), &style, most);
            let text = self.turn(line, rect(left + 22.0, line.min.y, wide, line.height()));
            self.write(ui, text, self.say(word), style, quiet);
            left += 22.0 + wide + 18.0;
        }
        line.max.y + 10.0
    }

    fn show_nothing(&self, ui: &mut Ui, body: Rect, row: &Row, quiet: Color) {
        let place = rect(body.center().x - 32.0, body.center().y - 60.0, 64.0, 64.0);
        show_drawing(ui, place, &row.icon);
        let line = rect(body.min.x, place.max.y + 10.0, body.width(), 40.0);
        write(ui, line, self.say(Word::NoPreview), TextStyle::new(13.0).max_lines(2), quiet, 0.5);
    }
}

/// The arrow keys go to the door that stands there, and Enter opens it. The doors are the last that were
/// drawn, so the focus moves among them by their number.
fn follow_arrows(ui: &mut Ui, doors: &[(Id, Rect)]) {
    for (key, way) in [
        (Key::Up, vec2(0.0, -1.0)),
        (Key::Down, vec2(0.0, 1.0)),
        (Key::Left, vec2(-1.0, 0.0)),
        (Key::Right, vec2(1.0, 0.0)),
    ] {
        if doors.is_empty() {
            return;
        }
        while ui.ctx.input.take_key(key) {
            match doors.iter().position(|(id, _)| ui.ctx.focus() == Some(*id)) {
                Some(now) => {
                    let next = next_door(doors[now].1, way, doors).unwrap_or(now);
                    ui.ctx.move_focus(next as i32 - now as i32);
                }
                None => {
                    ui.ctx.set_focus(None);
                    ui.ctx.move_focus(-(doors.len() as i32));
                }
            }
        }
    }
}

fn next_door(from: Rect, way: Vec2, doors: &[(Id, Rect)]) -> Option<usize> {
    let far = |place: &Rect| {
        let by = place.center() - from.center();
        let (along, beside) = (by.x * way.x + by.y * way.y, (by.x * way.y).abs() + (by.y * way.x).abs());
        // Those beside each other are not below each other.
        let is_below = place.min.x < from.max.x - 1.0 && from.min.x < place.max.x - 1.0;
        (along > 4.0 && is_below == (way.x == 0.0)).then_some(along * 2.0 + beside)
    };
    let all = doors.iter().enumerate().filter_map(|(index, (_, place))| Some((far(place)?, index)));
    all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, index)| index)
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
    roll(ui, &Scroll::vertical(), body.height(), |ui| {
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

#[cfg(test)]
mod tests {
    use super::columns_of;

    #[test]
    fn groups_stand_in_columns_that_are_as_short_as_they_can_be() {
        let of = |groups: &[usize], count: usize| {
            columns_of(groups.len(), count, |columns| {
                let mut ends = vec![0; count];
                groups.iter().zip(columns).for_each(|(rows, column)| ends[*column] += rows + 1);
                ends.into_iter().max().unwrap() as f32
            })
        };
        assert_eq!(of(&[5, 3, 3, 2], 3), [0, 1, 2, 2]);
        assert_eq!(of(&[5, 3, 3, 2], 2), [0, 0, 1, 1]);
        assert_eq!(of(&[5, 3, 3, 2], 1), [0; 4]);
        assert_eq!(of(&[1, 1, 9], 3), [0, 0, 1]);
        assert_eq!(of(&[2, 2, 2, 2], 4), [0, 1, 2, 3]);
        assert_eq!(of(&[4], 1), [0]);
    }
}
