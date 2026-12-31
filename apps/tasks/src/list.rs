//! The list with its columns.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Rect, Scroll, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::percent;
use plumora_files::shown;
use plumora_look::words::to_say;
use plumora_look::{Desktop, Icon as Drawing, Picture, button, layout, picture, show_icon};

use crate::rows::{Key, Order, Row};

const HIGH: f32 = 46.0;
const HEAD: f32 = 30.0;
const ICON: f32 = 28.0;
const PADDING: f32 = 12.0;
/// Of the numbers, from the end of the line on.
const COLUMNS: [(Order, &str, f32); 3] = [
    (Order::Disk, to_say("Disk"), 100.0),
    (Order::Memory, to_say("Memory"), 118.0),
    (Order::Processor, to_say("Processor"), 134.0),
];
const NAME: &str = to_say("Name");
const DESKTOP: Picture = picture!("icons", "display");
const SYSTEM: Picture = picture!("icons", "computer");
const TITLE: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);

/// Which order somebody wants now, if another one was clicked.
pub fn head(ui: &mut Ui, place: Rect, order: Order, is_turned: bool, desktop: &Desktop) -> Option<Order> {
    let is_mirrored = desktop.words.is_from_right();
    let mut wanted = None;
    let mut one = |ui: &mut Ui, place: Rect, is: Order, name: &str, at_end: bool| {
        let name = desktop.words.say(name);
        let response = button(ui, ("order", name), place.expand2(vec2(0.0, -2.0)), false);
        let text = layout(ui, name, &TITLE, Some(place.width() - 26.0));
        let ink = if order == is { ui.surface.text() } else { ui.surface.secondary() };
        // The numbers end where the name of their column ends.
        let from_left = at_end == is_mirrored;
        let left = if from_left { place.min.x + 8.0 } else { place.max.x - 8.0 - text.size.x };
        ui.painter().text(vec2(left, place.center().y - 0.5 * text.size.y), &text, ink);
        if order == is {
            // A list by names begins with A, and one by numbers with the most.
            let icon = if is_turned == (is == Order::Name) { Icon::ChevronDown } else { Icon::ChevronUp };
            let x = if from_left { left + text.size.x + 9.0 } else { left - 9.0 };
            ui.painter().icon(vec2(x, place.center().y), 12.0, icon, ink);
        }
        ui.describe(|| AccessNode::new(response.id, Role::Button, place, name).toggled(order == is));
        if response.clicked {
            wanted = Some(is);
        }
    };
    let mut from = 0.0;
    for (is, name, wide) in COLUMNS {
        one(ui, column(place, from, wide, is_mirrored), is, name, true);
        from += wide;
    }
    one(ui, column(place, from, place.width() - from, is_mirrored), Order::Name, NAME, false);
    wanted
}

pub const fn high_of_head() -> f32 {
    HEAD
}

/// A part of a line, measured from its end.
fn column(line: Rect, from: f32, wide: f32, is_mirrored: bool) -> Rect {
    let left = if is_mirrored { line.min.x + from } else { line.max.x - from - wide };
    rect(left, line.min.y, wide, line.height())
}

/// The one that was clicked.
pub fn show(ui: &mut Ui, rows: &[Row], chosen: Option<&Key>, desktop: &Desktop) -> Option<Key> {
    let mut clicked = None;
    ui.spacing = 0.0;
    Scroll::vertical().show_rows(ui, HIGH, rows.len(), |ui, seen| {
        for row in rows.get(seen).unwrap_or_default() {
            if line(ui, row, chosen == Some(&row.key), desktop) {
                clicked = Some(row.key.clone());
            }
        }
    });
    clicked
}

fn line(ui: &mut Ui, row: &Row, is_chosen: bool, desktop: &Desktop) -> bool {
    let is_mirrored = desktop.words.is_from_right();
    let place = ui.allocate(vec2(ui.available_width(), HIGH)).expand2(vec2(0.0, -1.0));
    if is_chosen {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place, 10.0, color);
    }
    let response = button(ui, &row.key, place, false);
    let need = &row.need;
    let numbers = [
        if need.disk == (0, 0) {
            "–".into()
        } else {
            desktop.words.fill("{size}/s", &[("size", &shown(need.disk.0 + need.disk.1))])
        },
        shown(need.memory),
        percent(need.processor),
    ];
    let mut from = 0.0;
    for ((_, _, wide), text) in COLUMNS.iter().zip(&numbers) {
        let cell = column(place, from, *wide, is_mirrored);
        let text = layout(ui, text, &TextStyle::new(13.5).max_lines(1), Some(wide - 8.0));
        let left = if is_mirrored { cell.min.x + 8.0 } else { cell.max.x - 8.0 - text.size.x };
        let ink = ui.surface.secondary();
        ui.painter().text(vec2(left, cell.center().y - 0.5 * text.size.y), &text, ink);
        from += wide;
    }
    let first = column(place, from, place.width() - from, is_mirrored);
    let icon = if is_mirrored { first.max.x - PADDING - ICON } else { first.min.x + PADDING };
    let icon = rect(icon, first.center().y - 0.5 * ICON, ICON, ICON);
    let drawing = match row.key {
        Key::Desktop => Drawing::Drawing(DESKTOP),
        Key::System => Drawing::Drawing(SYSTEM),
        _ => desktop.programs.icon_called(&row.icon, (ICON * ui.ctx.pixels_per_point()).ceil() as u32),
    };
    show_icon(ui, icon, &drawing);
    let room = (first.width() - ICON - 2.0 * PADDING - 6.0).max(20.0);
    let mut lines = vec![(layout(ui, &row.name, &TextStyle::new(14.0).max_lines(1), Some(room)), ui.surface.text())];
    if !row.note.is_empty() {
        lines.push((layout(ui, &row.note, &TextStyle::new(12.0).max_lines(1), Some(room)), ui.surface.secondary()));
    }
    let mut top = first.center().y - 0.5 * lines.iter().map(|(text, _)| text.size.y).sum::<f32>();
    for (text, ink) in &lines {
        let left = if is_mirrored { icon.min.x - 10.0 - text.size.x } else { icon.max.x + 10.0 };
        ui.painter().text(vec2(left, top), text, *ink);
        top += text.size.y;
    }
    let told = format!("{}, {}, {}", row.name, numbers[2], numbers[1]);
    ui.describe(|| AccessNode::new(response.id, Role::ListItem, place, &told).toggled(is_chosen));
    response.clicked
}
