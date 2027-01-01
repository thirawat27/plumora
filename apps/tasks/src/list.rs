//! The list with its columns.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::is_runner;
use plumora_busy::percent;
use plumora_files::shown;
use plumora_look::words::to_say;
use plumora_look::{
    Desktop, Icon as Drawing, PROGRAM, Picture, button, layout, layout_line, picture, rolls, show_icon,
};

use crate::rows::{Key, Order, Row, Sign, long};

const HIGH: f32 = 46.0;
const HEAD: f32 = 30.0;
const ICON: f32 = 28.0;
const PADDING: f32 = 12.0;
/// Free at the sides of the lists, up to the edges of the window.
pub const BESIDE: f32 = 18.0;
/// Of the numbers, from the end of the line on.
const COLUMNS: [(Order, &str, f32); 3] = [
    (Order::Disk, to_say("Disk"), 100.0),
    (Order::Memory, to_say("Memory"), 118.0),
    (Order::Processor, to_say("Processor"), 134.0),
];
/// What the numbers are called when they are added up.
const SUMS: [&str; 3] = [to_say("Disk in all"), to_say("Most memory"), to_say("Processor time")];
const NAME: &str = to_say("Name");
const DESKTOP: Picture = picture!("icons", "display");
const SYSTEM: Picture = picture!("icons", "computer");
const TERMINAL: Picture = picture!("icons", "terminal");
/// Something without a window.
const BEHIND: Picture = picture!("icons", "machine");
const TITLE: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);

/// Which order somebody wants now, if another one was clicked.
pub fn head(
    ui: &mut Ui,
    place: Rect,
    (order, is_turned): (Order, bool),
    is_sum: bool,
    desktop: &Desktop,
) -> Option<Order> {
    let is_mirrored = desktop.words.is_from_right();
    let mut wanted = None;
    let mut one = |ui: &mut Ui, place: Rect, is: Order, name: &str, at_end: bool| {
        let name = desktop.words.say(name);
        let response = button(ui, ("order", name), place.expand2(vec2(0.0, -2.0)), false);
        let text = layout_line(ui, name, &TITLE, place.width() - 26.0);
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
    for ((is, name, wide), sum) in COLUMNS.into_iter().zip(SUMS) {
        let name = if is_sum { sum } else { name };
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
    let name = ui.name("rows");
    let (area, scroll) = rolls(ui.area(), BESIDE);
    ui.at(name, area, |ui| {
        ui.spacing = 0.0;
        scroll.show_rows(ui, HIGH, rows.len(), |ui, seen| {
            for row in rows.get(seen).unwrap_or_default() {
                if line(ui, row, chosen == Some(&row.key), desktop) {
                    clicked = Some(row.key.clone());
                }
            }
        });
    });
    clicked
}

fn numbers(row: &Row, desktop: &Desktop) -> [String; 3] {
    let need = &row.need;
    let moved = need.disk.0 + need.disk.1;
    let disk = match (moved, row.spent) {
        (0, _) => "–".into(),
        (_, Some(_)) => shown(moved),
        (_, None) => desktop.words.fill("{size}/s", &[("size", &shown(moved))]),
    };
    let processor = row.spent.map_or_else(|| percent(need.processor), |spent| long(spent, &desktop.words));
    [disk, shown(need.memory), processor]
}

/// Only programs with a window have an icon of their own.
fn drawing(row: &Row, pixels: u32, desktop: &Desktop) -> Drawing {
    let name = match &row.sign {
        Sign::Desktop => return Drawing::Drawing(DESKTOP),
        Sign::System => return Drawing::Drawing(SYSTEM),
        Sign::Named(name) => name,
    };
    match desktop.programs.icon_called(name, pixels) {
        Drawing::Drawing(PROGRAM) if is_runner(name) => Drawing::Drawing(TERMINAL),
        Drawing::Drawing(PROGRAM) if !matches!(row.key, Key::Program(_)) => Drawing::Drawing(BEHIND),
        found => found,
    }
}

fn line(ui: &mut Ui, row: &Row, is_chosen: bool, desktop: &Desktop) -> bool {
    let is_mirrored = desktop.words.is_from_right();
    let place = ui.allocate(vec2(ui.available_width(), HIGH)).expand2(vec2(0.0, -1.0));
    if is_chosen {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place, 10.0, color);
    }
    let response = button(ui, &row.key, place, false);
    let numbers = numbers(row, desktop);
    let mut from = 0.0;
    for ((_, _, wide), text) in COLUMNS.iter().zip(&numbers) {
        let cell = column(place, from, *wide, is_mirrored);
        let text = layout_line(ui, text, &TextStyle::new(13.5).max_lines(1), wide - 8.0);
        let left = if is_mirrored { cell.min.x + 8.0 } else { cell.max.x - 8.0 - text.size.x };
        let ink = ui.surface.secondary();
        ui.painter().text(vec2(left, cell.center().y - 0.5 * text.size.y), &text, ink);
        from += wide;
    }
    let first = column(place, from, place.width() - from, is_mirrored);
    let icon = if is_mirrored { first.max.x - PADDING - ICON } else { first.min.x + PADDING };
    let icon = rect(icon, first.center().y - 0.5 * ICON, ICON, ICON);
    let drawing = drawing(row, (ICON * ui.ctx.pixels_per_point()).ceil() as u32, desktop);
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
