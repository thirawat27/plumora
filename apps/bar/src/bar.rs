//! The bar as docs/screenshots/desktop-light.png shows it. All lengths are in points.

use alovira::{Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::settings::{BAR_DATE, Settings};
use plumora_look::surface::{Area, Depth, Edges, Layer, Look, Screen};
use plumora_look::{Desktop, Picture, Program, button, panel, show_picture};

use crate::clock::Now;
use crate::programs::{ALL, LOGO, OVERVIEW};

/// Between the bar and the edge of the screen, and above it for its shadow.
const MARGIN: f32 = 10.0;
const HEIGHT: f32 = 56.0;
const CORNERS: f32 = 16.0;
/// Between the end of the bar and what is on it.
const PADDING: f32 = 8.0;

const BUTTON: f32 = 44.0;
/// The first one is a little wider.
const FIRST: f32 = 48.0;
const BETWEEN: f32 = 4.0;
/// Between two groups, with a line in the middle.
const GROUP: f32 = 16.0;
const LOGO_SIZE: f32 = 32.0;
const ICON_SIZE: f32 = 30.0;

const TIME: TextStyle = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
const DATE: TextStyle = TextStyle::new(12.0).max_lines(1);

pub struct Bar;

impl Program for Bar {
    fn layers(&self, screens: &[Screen]) -> Vec<Layer> {
        let edges = Edges { bottom: true, left: true, right: true, top: false };
        let bar = |screen: &Screen| Layer {
            name: "plumora-bar",
            screen: screen.id,
            depth: Depth::Top,
            edges,
            size: (0, (HEIGHT + 2.0 * MARGIN) as u32),
            // The shadow above lies on the windows.
            keeps: (HEIGHT + MARGIN) as i32,
        };
        screens.iter().map(bar).collect()
    }

    fn look(&self, _: &Layer, (width, height): (u32, u32)) -> Look {
        let (width, height) = (width.cast_signed(), height.cast_signed());
        let (margin, tall) = (MARGIN as i32, HEIGHT as i32);
        Look {
            // The edge of the screen belongs to it, because it is the easiest to hit.
            input: Some(vec![Area::new(0, margin, width, height - margin)]),
            blurred: Area::new(margin, margin, width - 2 * margin, tall).rounded(CORNERS as i32),
        }
    }

    fn draw(&mut self, _: &Layer, ui: &mut Ui, desktop: &mut Desktop) {
        let place = rect(MARGIN, MARGIN, ui.area().width() - 2.0 * MARGIN, HEIGHT);
        panel(ui, place, CORNERS);
        let after = show_programs(ui, place);
        show_clock(ui, place, after, &desktop.settings);
    }
}

/// Returns where they end.
fn show_programs(ui: &mut Ui, bar: Rect) -> f32 {
    let top = bar.min.y + (HEIGHT - BUTTON) / 2.0;
    let first = rect(bar.min.x + PADDING, top, FIRST, BUTTON);
    // What these two open does not exist yet.
    show_button(ui, LOGO, first, LOGO_SIZE);
    let second = rect(first.max.x + BETWEEN, top, BUTTON, BUTTON);
    show_button(ui, OVERVIEW, second, ICON_SIZE);

    let line = second.max.x + GROUP / 2.0;
    let color = ui.surface.separator();
    ui.painter().line(vec2(line, bar.center().y - 13.0), vec2(line, bar.center().y + 13.0), 1.0, color);

    let mut left = second.max.x + GROUP;
    for program in &ALL {
        if show_button(ui, program.picture, rect(left, top, BUTTON, BUTTON), ICON_SIZE) {
            program.start();
        }
        left += BUTTON + BETWEEN;
    }
    left
}

/// Says whether it was clicked.
fn show_button(ui: &mut Ui, picture: Picture, place: Rect, size: f32) -> bool {
    let response = button(ui, picture.name, place, false);
    show_picture(ui, Rect::from_center_size(place.center(), vec2(size, size)), picture);
    response.clicked
}

/// At the right end, if there is room behind `after`.
fn show_clock(ui: &mut Ui, bar: Rect, after: f32, settings: &Settings) {
    let now = Now::read(settings);
    ui.ctx.request_repaint_after(now.rest());
    let (time, date) = (ui.layout_text(&now.time(), &TIME, None), ui.layout_text(&now.date(), &DATE, None));
    let right = bar.max.x - PADDING - 12.0;
    let (text, quiet) = (ui.surface.text(), ui.surface.secondary());
    if right - time.size.x < after {
        return;
    }
    let has_date = settings.get(&BAR_DATE) && right - date.size.x >= after;
    let high = if has_date { time.size.y + date.size.y } else { time.size.y };
    let top = (bar.center().y - high / 2.0).round();
    ui.painter().text(vec2(right - time.size.x, top), &time, text);
    if has_date {
        ui.painter().text(vec2(right - date.size.x, top + time.size.y), &date, quiet);
    }
}
