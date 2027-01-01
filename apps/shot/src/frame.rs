//! What lies around the chosen part: the picture itself, the dim rest, its edges and what is said about it.

use alovira::{Color, Corners, Cursor, Mask, Outline, Rect, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_look::{layout, panel};

use crate::area::Grip;
use crate::shot::Shot;

const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.45);
/// Before anything is chosen, so that everybody sees that the screen stands still.
const LESS_DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.18);
const BEHIND: Color = Color::hex(0x24_25_2C);
/// The room beside a window that is drawn on: above for a word, below for the bar.
const ROOM: (f32, f32, f32) = (40.0, 56.0, 84.0);
const SIZE: TextStyle = TextStyle::new(12.5).weight(Weight::Medium).max_lines(1);
const SAYS: TextStyle = TextStyle::new(14.0).weight(Weight::Medium).max_lines(1);

/// Where the picture is on its screen.
pub fn place(shot: &Shot, all: Rect) -> Rect {
    if !shot.is_window {
        return all;
    }
    let (beside, above, below) = ROOM;
    let room = Rect::from_min_max(all.min + vec2(beside, above), all.max - vec2(beside, below));
    let size = vec2(shot.picture.size.0 as f32, shot.picture.size.1 as f32);
    // A window on the screen is no larger than it was.
    let scale = (room.width() / size.x).min(room.height() / size.y).min(1.0);
    Rect::from_center_size(room.center(), size * scale)
}

pub fn image(ui: &mut Ui, shot: &mut Shot, place: Rect, all: Rect) {
    if shot.is_window {
        ui.painter().fill(all, Corners::Sharp, BEHIND);
    }
    let (wide, high) = shot.picture.size;
    let image = shot.image.or_else(|| ui.ctx.add_image(wide, high, shot.picture.pixels.clone()));
    shot.image = image;
    if let Some(image) = image {
        ui.painter().image(place, Corners::Sharp, image);
    }
}

/// Everything beside the part.
pub fn dim(ui: &mut Ui, all: Rect, part: Option<Rect>) {
    match part {
        Some(part) => {
            let around = Mask::outside(Outline::new(part, Corners::Sharp));
            ui.masked(around, |ui| ui.painter().fill(all, Corners::Sharp, DIM));
        }
        None => ui.painter().fill(all, Corners::Sharp, LESS_DIM),
    }
}

/// The line around the part, the places to take it, and how many pixels it has.
pub fn edges(ui: &mut Ui, place: Rect, (wide, high): (i32, i32), has_grips: bool) {
    let accent = ui.ctx.theme.accent;
    ui.painter().stroke(place.expand(1.5), Corners::Sharp, 1.5, accent);
    let middle = place.center();
    if has_grips {
        for x in [place.min.x, middle.x, place.max.x] {
            for y in [place.min.y, middle.y, place.max.y] {
                if vec2(x, y) != middle {
                    let dot = Rect::from_center_size(vec2(x, y), Vec2::splat(11.0));
                    ui.painter().fill(dot, Corners::Capsule, Color::WHITE);
                    ui.painter().fill(dot.shrink(2.0), Corners::Capsule, accent);
                }
            }
        }
    }
    let text = layout(ui, &format!("\u{2066}{wide} × {high}\u{2069}"), &SIZE, None);
    let size = text.size + vec2(18.0, 8.0);
    let all = ui.area();
    let left = place.min.x.min(all.max.x - size.x - 6.0).max(all.min.x + 6.0);
    let above = place.min.y - size.y - 10.0;
    let top = if above >= all.min.y + 4.0 { above } else { place.min.y + 10.0 };
    let word = rect(left.round(), top.round(), size.x, size.y);
    ui.painter().fill(word, Corners::Capsule, Color::rgba(0.0, 0.0, 0.0, 0.72));
    ui.painter().text(word.min + vec2(9.0, 4.0), &text, Color::WHITE);
}

/// A word at the top, for whoever does not know what to do.
pub fn say(ui: &mut Ui, all: Rect, text: &str) {
    let text = layout(ui, text, &SAYS, None);
    let size = text.size + vec2(32.0, 18.0);
    let place = rect((all.center().x - 0.5 * size.x).round(), all.min.y + 12.0, size.x, size.y);
    panel(ui, place, 0.5 * size.y);
    let ink = ui.surface.text();
    ui.painter().text(place.min + vec2(16.0, 9.0), &text, ink);
}

pub fn cursor(grip: Grip) -> Cursor {
    let Grip { left, right, top, bottom } = grip;
    match (left || right, top || bottom) {
        (true, true) if left == top => Cursor::ResizeDiagonal,
        (true, true) => Cursor::ResizeAntiDiagonal,
        (true, false) => Cursor::ResizeHorizontal,
        (false, true) => Cursor::ResizeVertical,
        (false, false) => Cursor::Grab,
    }
}

/// Red, green and blue.
pub fn parts(color: Color) -> [u8; 3] {
    [color.r, color.g, color.b].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}
