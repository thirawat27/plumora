//! Windows made small, beside the button that stands for them. They show what happens in the window.

use crate::told::told;
use alovira::text::TextLayout;
use alovira::{Id, ImageId, Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_surface::{Side, WindowId, Wish};

use crate::desktop::Desktop;
use crate::parts::button;
use crate::pictures::show_icon;
use crate::text::layout;
use crate::window::CORNERS;

const TITLE: TextStyle = TextStyle::new(13.0).max_lines(1);
/// The room for the picture of a window.
const PICTURE: Vec2 = Vec2::new(216.0, 130.0);
/// Between the edge of a small window and what is in it.
const INNER: f32 = 8.0;
/// The line with the title.
const ROW: f32 = 24.0;
const ICON: f32 = 16.0;
const CLOSE: f32 = 22.0;
/// Between two of them.
const BETWEEN: f32 = 4.0;
/// Between them and the edge of their panel.
const PADDING: f32 = 6.0;
const ITEM: Vec2 = Vec2::new(PICTURE.x + 2.0 * INNER, PICTURE.y + 3.0 * INNER + ROW);

/// A window that is shown small.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Small {
    pub id: WindowId,
    pub title: String,
    /// What the window says of its program.
    pub program: String,
    /// It has the keyboard.
    pub active: bool,
}

/// Beside an upright bar they lie below each other.
pub(crate) fn is_column(side: Side) -> bool {
    matches!(side, Side::Left | Side::Right)
}

/// How large the panel is with so many of them.
pub(crate) fn size(count: usize, is_column: bool) -> Vec2 {
    let count = count as f32;
    let long = |one: f32| count * one + (count - 1.0) * BETWEEN;
    let all = if is_column { vec2(ITEM.x, long(ITEM.y)) } else { vec2(long(ITEM.x), ITEM.y) };
    all + vec2(PADDING, PADDING) * 2.0
}

/// Says what somebody wants from one of them.
pub(crate) fn draw(
    ui: &mut Ui,
    ground: Rect,
    (all, is_column): (&[Small], bool),
    desktop: &mut Desktop,
) -> Option<(WindowId, Wish)> {
    let scale = ui.ctx.pixels_per_point();
    let shown = ((PICTURE.x * scale).ceil() as u32, (PICTURE.y * scale).ceil() as u32);
    desktop.watch(all.iter().map(|small| (small.id, shown)).collect());
    let is_from_right = desktop.words.is_from_right();
    let mut wish = None;
    for (number, small) in all.iter().enumerate() {
        let number = if is_from_right && !is_column { all.len() - 1 - number } else { number } as f32;
        let away =
            if is_column { vec2(0.0, number * (ITEM.y + BETWEEN)) } else { vec2(number * (ITEM.x + BETWEEN), 0.0) };
        let place = Rect::from_min_size(ground.min + vec2(PADDING, PADDING) + away, ITEM);
        wish = show_one(ui, place, small, desktop, is_from_right).map(|wish| (small.id, wish)).or(wish);
    }
    wish
}

fn show_one(ui: &mut Ui, place: Rect, small: &Small, desktop: &Desktop, is_from_right: bool) -> Option<Wish> {
    let whole = button(ui, ("window", small.id.0), place, small.active);
    told(ui, &whole, place, &small.title);
    let row = rect(place.min.x + INNER, place.min.y + INNER, PICTURE.x, ROW);
    let at = |left: f32, wide: f32| if is_from_right { row.max.x - left - wide } else { row.min.x + left };
    let middle = row.center().y;
    let pixels = (ICON * ui.ctx.pixels_per_point()).round() as u32;
    let icon = desktop.programs.icon_of_window(&small.program, pixels);
    show_icon(ui, rect(at(0.0, ICON), middle - ICON / 2.0, ICON, ICON), &icon);
    let (title, color) = (line(ui, &small.title, PICTURE.x - ICON - CLOSE - 2.0 * INNER), ui.surface.text());
    let left = at(ICON + INNER, title.size.x);
    ui.painter().text(vec2(left.round(), (middle - title.size.y / 2.0).round()), &title, color);

    let cross = rect(at(PICTURE.x - CLOSE, CLOSE), middle - CLOSE / 2.0, CLOSE, CLOSE);
    let close = button(ui, ("close", small.id.0), cross, false);
    told(ui, &close, cross, desktop.words.say("Close"));
    let (center, long) = (cross.center(), 4.0);
    for turn in [vec2(long, long), vec2(long, -long)] {
        ui.painter().line(center - turn, center + turn, 1.4, color);
    }

    let room = Rect::from_min_size(vec2(row.min.x, row.max.y + INNER), PICTURE);
    show_window(ui, room, (small.id, &small.program), 48.0, desktop);
    if close.clicked {
        return Some(Wish::Close);
    }
    (whole.clicked && !close.hovered).then_some(Wish::Use)
}

/// Shows how a window looks now, or the icon of its program in this size until that is known.
pub fn show_window(ui: &mut Ui, room: Rect, (window, program): (WindowId, &str), icon: f32, desktop: &Desktop) {
    match image(ui, window, desktop) {
        Some((image, size, whole)) => {
            let place = within(room, size);
            let corners = corners_of(place.width() * ui.ctx.pixels_per_point() / whole);
            ui.painter().image(place, corners, image);
            // A white window on a white card has no edge of its own.
            let line = ui.surface.text().fade(0.2);
            ui.painter().stroke(place, corners, 1.0, line);
        }
        None => {
            let size = icon.min(room.width()).min(room.height());
            let icon = desktop.programs.icon_of_window(program, (size * ui.ctx.pixels_per_point()).round() as u32);
            show_icon(ui, Rect::from_center_size(room.center(), vec2(size, size)), &icon);
        }
    }
}

/// The corners of a window that is so many times as large as it is. They are as round as on the window itself, where its
/// picture has nothing but black, and never sharp.
fn corners_of(scale: f32) -> f32 {
    ((CORNERS + 2.0) * scale).max(6.0)
}

/// The last picture of a window, its size in pixels, and how wide the window itself is.
fn image(ui: &mut Ui, window: WindowId, desktop: &Desktop) -> Option<(ImageId, Vec2, f32)> {
    let taken = desktop.picture(window)?;
    let (width, height) = taken.picture.size;
    let id = Id::new(("picture of a window", window.0));
    let known: Option<(ImageId, u32)> = ui.ctx.get(id);
    let image = match known {
        Some((image, number)) if number == taken.number => image,
        Some((image, _)) if ui.ctx.update_image(image, width, height, taken.picture.pixels.clone()) => image,
        _ => ui.ctx.add_image(width, height, taken.picture.pixels.clone())?,
    };
    ui.ctx.set(id, (image, taken.number));
    Some((image, vec2(width as f32, height as f32), taken.picture.whole.0.max(1) as f32))
}

/// In the middle of the room, and as large as fits, but never larger than its own pixels are.
fn within(room: Rect, size: Vec2) -> Rect {
    let scale = (room.width() / size.x).min(room.height() / size.y).min(1.0);
    Rect::from_center_size(room.center(), size * scale)
}

fn line(ui: &mut Ui, text: &str, long: f32) -> std::sync::Arc<TextLayout> {
    layout(ui, text, &TITLE, Some(long))
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::{BETWEEN, ITEM, PADDING, corners_of, size, within};

    #[test]
    fn a_picture_keeps_its_shape() {
        let room = rect(0.0, 0.0, 200.0, 100.0);
        assert_eq!(within(room, vec2(400.0, 100.0)), rect(0.0, 25.0, 200.0, 50.0));
        assert_eq!(within(room, vec2(300.0, 300.0)), rect(50.0, 0.0, 100.0, 100.0));
        assert_eq!(within(room, vec2(20.0, 10.0)), rect(90.0, 45.0, 20.0, 10.0));
    }

    #[test]
    fn corners_are_as_round_as_on_the_window() {
        assert_eq!(corners_of(1.0), 18.0);
        assert_eq!(corners_of(0.5), 9.0);
        assert_eq!(corners_of(0.1), 6.0);
    }

    #[test]
    fn the_panel_grows_along_the_bar() {
        let edge = vec2(PADDING, PADDING) * 2.0;
        assert_eq!(size(1, false), ITEM + edge);
        assert_eq!(size(3, false), vec2(3.0 * ITEM.x + 2.0 * BETWEEN, ITEM.y) + edge);
        assert_eq!(size(2, true), vec2(ITEM.x, 2.0 * ITEM.y + BETWEEN) + edge);
    }
}
