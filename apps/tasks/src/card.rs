//! Cards with what is known of a part of the computer: graphs, bars, and lines with a name and a value.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Corners, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::percent;
use plumora_look::{ground, told_heading, told_text};

use crate::lay::{Lay, write, write_end};

const HEADING: TextStyle = TextStyle::new(13.5).weight(Weight::Semibold);
const BIG: TextStyle = TextStyle::new(18.0).weight(Weight::Semibold);
const NAME: TextStyle = TextStyle::new(13.0);
const VALUE: TextStyle = TextStyle::new(13.0).weight(Weight::Semibold);
const SMALL: TextStyle = TextStyle::new(11.0);
const HIGH_HEADING: f32 = 28.0;
const PADDING: f32 = 14.0;
/// Above the first part and below the last one.
const EDGE: f32 = 10.0;

pub struct Card {
    pub title: String,
    /// Such as the model.
    pub note: String,
    pub parts: Vec<Part>,
    /// Whether it stands in the second column when there are two.
    pub is_second: bool,
}

pub enum Part {
    /// What counts the most, and something small at the end of its line.
    Big(String, String),
    Fact {
        name: String,
        value: String,
        is_much: bool,
    },
    /// The last two minutes. With two rows the second one hangs down from the middle.
    Graph {
        rows: Vec<Vec<Option<f32>>>,
        most: f32,
        color: u32,
    },
    /// How much of something is used, between 0 and 1.
    Meter {
        part: f32,
        color: u32,
        is_much: bool,
    },
    /// A whole that several share, with their names and values below it.
    Shares(Vec<Share>),
    /// Only their colors, names and values.
    Names(Vec<Share>),
    Cores {
        all: Vec<Core>,
        color: u32,
    },
    /// Between two things in a card.
    Line,
}

pub struct Share {
    pub part: f32,
    /// How strong its color is.
    pub shade: f32,
    pub color: u32,
    pub name: String,
    pub value: String,
}

impl Share {
    fn color(&self) -> Color {
        Color::hex(self.color).fade(self.shade)
    }
}

pub struct Core {
    /// For whoever does not see it.
    pub name: String,
    pub part: f32,
    pub before: Vec<Option<f32>>,
}

/// How the cells of the cores lie: in how many columns, and how wide and high each is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cells {
    columns: usize,
    wide: f32,
    high: f32,
}

const BETWEEN: f32 = 6.0;
const NAME_HIGH: f32 = 22.0;

fn high_of_names(all: &[Share]) -> f32 {
    NAME_HIGH * all.len() as f32
}

/// The more there are, the smaller they get.
fn cells(count: usize, room: f32) -> Cells {
    let (least, high) = match count {
        0..=16 => (82.0, 48.0),
        17..=64 => (58.0, 40.0),
        _ => (44.0, 32.0),
    };
    let columns = (((room + BETWEEN) / (least + BETWEEN)) as usize).clamp(1, count.max(1));
    // A few are not as wide as the card.
    let wide = ((room + BETWEEN) / columns as f32 - BETWEEN).min(2.0 * least);
    Cells { columns, wide, high }
}

fn high(part: &Part, room: f32) -> f32 {
    match part {
        Part::Big(..) => 28.0,
        Part::Fact { .. } => 24.0,
        Part::Graph { .. } => 66.0,
        Part::Meter { .. } => 16.0,
        Part::Shares(all) => 22.0 + high_of_names(all),
        Part::Names(all) => high_of_names(all),
        Part::Cores { all, .. } => {
            let cells = cells(all.len(), room);
            all.len().div_ceil(cells.columns) as f32 * (cells.high + BETWEEN) + 4.0
        }
        Part::Line => 13.0,
    }
}

/// Draws it from here on, and says where it ends.
pub fn show(ui: &mut Ui, card: &Card, lay: Lay, top: f32) -> f32 {
    let lay = lay.with(rect(lay.area.min.x, top, lay.wide(), 0.0));
    let (ink, faint) = (ui.surface.text(), ui.surface.secondary());
    let heading = lay.line(0.0, HIGH_HEADING).without(PADDING);
    let wide = write(ui, heading.part(0.0, 0.7 * heading.wide()), &card.title, &HEADING, faint);
    write_end(ui, heading.part(wide + 12.0, heading.wide()), &card.note, &SMALL, faint);
    told_heading(ui, ("card", &card.title), heading.area, &card.title);
    if !card.note.is_empty() {
        told_text(ui, ("note of card", &card.title), heading.area, &card.note);
    }
    let room = lay.wide() - 2.0 * PADDING;
    let all: f32 = card.parts.iter().map(|part| high(part, room)).sum();
    let place = lay.line(HIGH_HEADING, all + 2.0 * EDGE);
    ground(ui, place.area);
    let mut from = EDGE;
    for (number, part) in card.parts.iter().enumerate() {
        let high = high(part, room);
        let row = place.line(from, high).without(PADDING);
        from += high;
        let name = (&card.title, number);
        match part {
            Part::Big(value, note) => {
                let wide = write(ui, row, value, &BIG, ink);
                write_end(ui, row.part(wide + 12.0, row.wide()), note, &NAME, faint);
                let told = if note.is_empty() { value.clone() } else { format!("{value}, {note}") };
                told_text(ui, name, row.area, &told);
            }
            Part::Fact { name: text, value, is_much } => {
                let ink = if *is_much { hot(ui) } else { ink };
                let wide = write_end(ui, row.part(0.25 * row.wide(), row.wide()), value, &VALUE, ink);
                write(ui, row.part(0.0, row.wide() - wide - 10.0), text, &NAME, faint);
                told_text(ui, name, row.area, &format!("{text}: {value}"));
            }
            Part::Graph { rows, most, color } => graph(ui, row.area.expand2(vec2(0.0, -5.0)), rows, *most, *color),
            Part::Meter { part, color, is_much } => {
                let color = if *is_much { hot(ui) } else { Color::hex(*color) };
                meter(ui, Lay { area: middle(row.area, 6.0), ..row }, *part, color);
            }
            Part::Shares(all) => {
                shares(ui, Lay { area: middle(row.line(0.0, 22.0).area, 10.0), ..row }, all);
                names(ui, row.line(22.0, high - 22.0), all, name);
            }
            Part::Names(all) => names(ui, row, all, name),
            Part::Cores { all, color } => cores(ui, row, all, *color),
            Part::Line => {
                let color = ui.surface.separator();
                ui.painter().fill(middle(row.area, 1.0), 0.0, color);
            }
        }
    }
    place.area.max.y
}

/// What is too warm or nearly full.
fn hot(ui: &Ui) -> Color {
    Color::hex(if ui.ctx.theme.dark { 0xFF_8A_7A } else { 0xC2_2F_2F })
}

fn middle(row: Rect, high: f32) -> Rect {
    rect(row.min.x, (row.center().y - 0.5 * high).round(), row.width(), high)
}

fn meter(ui: &mut Ui, lay: Lay, part: f32, color: Color) {
    let track = ui.surface.fill();
    ui.painter().fill(lay.area, Corners::Capsule, track);
    let wide = part.clamp(0.0, 1.0) * lay.wide();
    if wide > 0.5 {
        ui.painter().fill(lay.part(0.0, wide.max(lay.area.height())).area, Corners::Capsule, color);
    }
}

/// The newest is always at the right, as in every graph of this window.
fn graph(ui: &mut Ui, place: Rect, rows: &[Vec<Option<f32>>], most: f32, color: u32) {
    let half = place.height() / rows.len().max(1) as f32;
    for (number, bars) in rows.iter().enumerate() {
        let is_hanging = number > 0;
        let base = if rows.len() > 1 { place.min.y + half } else { place.max.y };
        let shade = if is_hanging { 0.5 } else { 0.9 };
        bars_of(
            ui,
            (rect(place.min.x, base, place.width(), half), is_hanging),
            bars,
            most,
            Color::hex(color).fade(shade),
        );
    }
}

/// `place` begins at the line on which the bars stand, or from which they hang.
fn bars_of(ui: &mut Ui, (place, is_hanging): (Rect, bool), bars: &[Option<f32>], most: f32, color: Color) {
    let step = place.width() / bars.len().max(1) as f32;
    let between = (0.25 * step).min(1.0);
    for (at, value) in bars.iter().enumerate() {
        let high = value.map_or(0.0, |value| (value / most.max(f32::MIN_POSITIVE)).clamp(0.0, 1.0) * place.height());
        let (high, color) = if high > 1.0 { (high, color) } else { (1.0, color.fade(0.4)) };
        let top = if is_hanging { place.min.y } else { place.min.y - high };
        ui.painter().fill(rect(place.min.x + at as f32 * step, top, step - between, high), 1.0, color);
    }
}

fn shares(ui: &mut Ui, bar: Lay, all: &[Share]) {
    let track = ui.surface.fill();
    ui.painter().fill(bar.area, 4.0, track);
    let mut from = 0.0;
    for share in all {
        let wide = share.part.clamp(0.0, 1.0) * bar.wide();
        if wide > 1.0 && share.shade > 0.0 {
            ui.painter().fill(bar.part(from, from + wide - 1.0).area, 3.0, share.color());
        }
        from += wide;
    }
}

fn names(ui: &mut Ui, lay: Lay, all: &[Share], name: (&String, usize)) {
    for (number, share) in all.iter().enumerate() {
        let row = lay.line(NAME_HIGH * number as f32, NAME_HIGH);
        let square = Rect::from_center_size(row.part(0.0, 10.0).area.center(), vec2(10.0, 10.0));
        let color = if share.shade > 0.0 { share.color() } else { ui.surface.fill() };
        ui.painter().fill(square, 3.0, color);
        let (ink, faint) = (ui.surface.text(), ui.surface.secondary());
        let wide = write_end(ui, row, &share.value, &VALUE, ink);
        write(ui, row.part(18.0, row.wide() - wide - 10.0), &share.name, &NAME, faint);
        told_text(ui, (name, number), row.area, &format!("{}: {}", share.name, share.value));
    }
}

fn cores(ui: &mut Ui, lay: Lay, all: &[Core], color: u32) {
    let Cells { columns, wide, high } = cells(all.len(), lay.wide());
    let (ink, faint, track) = (ui.surface.text(), ui.surface.secondary(), ui.surface.fill());
    let clip = ui.clip();
    for (number, core) in all.iter().enumerate() {
        let from = (number % columns) as f32 * (wide + BETWEEN);
        let cell = lay.line((number / columns) as f32 * (high + BETWEEN), high).part(from, from + wide);
        // There can be hundreds of them, and only some are seen.
        if !cell.area.intersects(clip) {
            continue;
        }
        ui.painter().fill(cell.area, 6.0, track.fade(0.5));
        let inner = cell.without(5.0);
        let text = inner.line(2.0, 14.0);
        // People count from one.
        let value = percent(core.part);
        let used = write(ui, text, &(number + 1).to_string(), &SMALL, faint);
        write_end(ui, text.part(used + 2.0, text.wide()), &value, &SMALL, ink);
        let bar = inner.line(high - 7.0, 4.0);
        meter(ui, bar, core.part, Color::hex(color));
        let graph = high - 7.0 - 18.0;
        if graph >= 6.0 {
            let place = rect(inner.area.min.x, bar.area.min.y - 2.0, inner.wide(), graph);
            // A bar that is thinner than a dot cannot be seen.
            let count = ((inner.wide() / 2.0) as usize).min(core.before.len());
            let bars = &core.before[core.before.len() - count..];
            bars_of(ui, (place, false), bars, 1.0, Color::hex(color).fade(0.55));
        }
        let id = ui.name(("core", number));
        ui.describe(|| {
            let mut node = AccessNode::new(id, Role::Meter, cell.area, core.name.as_str());
            node.value = Some(value);
            node
        });
    }
}

#[cfg(test)]
mod tests {
    use super::cells;

    #[test]
    fn one_core_and_many_have_their_place() {
        let one = cells(1, 375.0);
        assert_eq!((one.columns, one.wide), (1, 164.0));
        for (count, room) in [(1, 90.0), (4, 375.0), (12, 375.0), (32, 375.0), (128, 375.0), (512, 552.0), (128, 30.0)]
        {
            let cells = cells(count, room);
            let wide = cells.columns as f32 * (cells.wide + 6.0) - 6.0;
            assert!(cells.columns >= 1 && wide <= room + 0.1, "{count}: {cells:?}");
        }
        assert!(cells(128, 375.0).columns > cells(64, 375.0).columns);
        assert!(cells(64, 375.0).columns > cells(16, 375.0).columns);
    }
}
