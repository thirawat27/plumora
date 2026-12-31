//! Draws the field and the list.

use alovira::{Color, Corners, Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_look::link::Drawn;
use plumora_look::{CALLS, Desktop, Picture, button, layout, show_face, show_picture};

pub const CORNERS: f32 = 16.0;
/// So many rows are seen, if the screen is high enough.
pub const MOST: usize = 7;
const WIDE: f32 = 580.0;
const ROW: f32 = 50.0;
const PAD: f32 = 14.0;
const FIELD: f32 = 38.0;
const FOOT: f32 = 34.0;
const ICON: f32 = 32.0;
/// Between the panel and the edges of the screen.
const AROUND: f32 = 12.0;

const TITLE: TextStyle = TextStyle::new(14.0).max_lines(1);
const ABOUT: TextStyle = TextStyle::new(12.0).max_lines(1);

pub struct Row {
    pub number: u32,
    pub title: String,
    /// A few more words below it, or nothing.
    pub about: String,
    pub sign: Sign,
    /// Whether anything comes of choosing it.
    pub can: bool,
}

pub enum Sign {
    Picture(Picture),
    /// Where a picture lies.
    File(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub panel: Rect,
    pub is_mirrored: bool,
}

impl Sheet {
    /// Its upper edge stays where it is, however many rows there are.
    pub fn new(all: Rect, rows: usize, is_mirrored: bool) -> Self {
        let wide = WIDE.min(all.width() - 2.0 * AROUND);
        let high = |rows: usize| PAD + FIELD + 8.0 + rows as f32 * ROW + FOOT;
        let room = all.height() - 2.0 * AROUND;
        let top = ((room - high(MOST)) * 0.4).max(0.0) + AROUND;
        let high = high(rows.clamp(1, MOST)).min(room);
        let left = (all.center().x - wide / 2.0).round();
        Self { panel: rect(left, (all.min.y + top).round(), wide, high.round()), is_mirrored }
    }

    pub fn search(&self) -> Rect {
        rect(self.panel.min.x + PAD, self.panel.min.y + PAD, self.panel.width() - 2.0 * PAD, FIELD)
    }

    fn list(&self) -> Rect {
        let top = self.search().max.y + 8.0;
        rect(self.panel.min.x + PAD, top, self.panel.width() - 2.0 * PAD, self.panel.max.y - FOOT - top)
    }

    /// How far it has to be rolled to see this row.
    pub fn roll_to(&self, row: usize, rolled: f32) -> f32 {
        let (top, high) = (row as f32 * ROW, self.list().height());
        rolled.min(top).max(top + ROW - high)
    }

    fn write(&self, ui: &mut Ui, room: Rect, text: &str, style: &TextStyle, ink: Color) {
        let text = layout(ui, text, style, Some(room.width().max(1.0)));
        let left = if self.is_mirrored { room.max.x - text.size.x } else { room.min.x };
        ui.painter().text(vec2(left.round(), (room.center().y - text.size.y / 2.0).round()), &text, ink);
    }
}

/// Says which row was clicked.
pub fn show_rows(
    ui: &mut Ui,
    sheet: &Sheet,
    rows: &[Row],
    (marked, rolled): (usize, &mut f32),
    desktop: &Desktop,
) -> Option<usize> {
    let room = sheet.list();
    if ui.ctx.input.pointer.is_some_and(|pointer| room.contains(pointer)) {
        *rolled -= ui.ctx.input.scroll.y;
    }
    let high = rows.len() as f32 * ROW;
    *rolled = rolled.clamp(0.0, (high - room.height()).max(0.0).ceil());
    let mut clicked = None;
    ui.clipped(room, |ui| {
        for (number, row) in rows.iter().enumerate() {
            let place = rect(room.min.x, room.min.y + number as f32 * ROW - *rolled, room.width(), ROW - 2.0);
            if place.max.y <= room.min.y || place.min.y >= room.max.y {
                continue;
            }
            if button(ui, ("row", row.number), place, number == marked).clicked {
                clicked = Some(number);
            }
            show_row(ui, sheet, place, row, desktop);
        }
    });
    if high > room.height() {
        let part = room.height() / high;
        let left = if sheet.is_mirrored { room.min.x - 7.0 } else { room.max.x + 4.0 };
        let bar = rect(left, room.min.y + *rolled * part, 3.0, (room.height() * part).max(20.0));
        let color = ui.surface.separator();
        ui.painter().fill(bar, Corners::Capsule, color);
    }
    clicked
}

fn show_row(ui: &mut Ui, sheet: &Sheet, place: Rect, row: &Row, desktop: &Desktop) {
    let left = if sheet.is_mirrored { place.max.x - 9.0 - ICON } else { place.min.x + 9.0 };
    let icon = Rect::from_center_size(vec2(left + ICON / 2.0, place.center().y), Vec2::splat(ICON));
    match &row.sign {
        Sign::Picture(picture) => show_picture(ui, icon, *picture),
        Sign::File(file) => {
            let drawn = Drawn { name: file.clone(), ..Drawn::default() };
            let pixels = (ICON * ui.ctx.pixels_per_point()).round() as u32;
            if let Some(picture) = desktop.programs.icon_drawn(&drawn, pixels) {
                show_face(ui, icon, 6.0, &picture);
            }
        }
    }
    let wide = place.width() - ICON - 32.0;
    let text = if sheet.is_mirrored { place.min.x + 12.0 } else { place.min.x + ICON + 20.0 };
    let line = |top: f32, high: f32| rect(text, place.min.y + top, wide, high);
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let ink = if row.can { ink } else { quiet };
    if row.about.is_empty() {
        return sheet.write(ui, line(0.0, place.height()), &row.title, &TITLE, ink);
    }
    sheet.write(ui, line(5.0, 21.0), &row.title, &TITLE, ink);
    sheet.write(ui, line(25.0, 17.0), &row.about, &ABOUT, quiet);
}

/// A few words where nothing is.
pub fn show_nothing(ui: &mut Ui, sheet: &Sheet, text: &str) {
    let (room, ink) = (sheet.list(), ui.surface.secondary());
    let text = layout(ui, text, &TITLE, Some(room.width() - 40.0));
    let place = room.center() - text.size / 2.0;
    ui.painter().text(vec2(place.x.round(), place.y.round()), &text, ink);
}

/// What the keys do, or what went wrong.
pub fn show_foot(ui: &mut Ui, sheet: &Sheet, text: &str, is_wrong: bool) {
    let room = rect(sheet.panel.min.x + PAD + 9.0, sheet.panel.max.y - FOOT, sheet.panel.width() - 46.0, FOOT);
    let ink = if is_wrong { CALLS } else { ui.surface.secondary() };
    sheet.write(ui, room, text, &ABOUT, ink);
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::Sheet;

    #[test]
    fn the_field_stays_where_it_is_and_all_of_it_on_the_screen() {
        for (wide, high) in [(1366.0, 768.0), (1024.0, 600.0), (640.0, 360.0), (320.0, 240.0)] {
            let all = rect(0.0, 0.0, wide, high);
            let sheets = [0, 1, 5, 100].map(|rows| Sheet::new(all, rows, false));
            for sheet in sheets {
                assert_eq!(sheet.search(), sheets[0].search());
                assert!(
                    sheet.panel.min.x >= 0.0 && sheet.panel.max.x <= wide && sheet.panel.max.y <= high,
                    "{sheet:?}"
                );
            }
        }
    }

    #[test]
    fn a_marked_row_is_seen() {
        let sheet = Sheet::new(rect(0.0, 0.0, 1000.0, 1000.0), 20, false);
        assert_eq!(sheet.roll_to(0, 300.0), 0.0);
        assert_eq!(sheet.roll_to(6, 0.0), 0.0);
        assert_eq!(sheet.roll_to(7, 0.0), 50.0);
    }
}
