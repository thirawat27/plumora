//! The windows, small and beside each other, to choose one of them.

use alovira::input::Key;
use alovira::{Rect, TextStyle, Ui, rect, vec2};
use plumora_look::surface::WindowId;
use plumora_look::{Desktop, button, layout_line, panel, show_window};

const TITLE: TextStyle = TextStyle::new(13.0).max_lines(1);
const BETWEEN: f32 = 14.0;
const ROW: f32 = 30.0;
const PAD: f32 = 10.0;
/// The largest that one gets.
const MOST: (f32, f32) = (300.0, 230.0);

/// The places of so many of them in this room.
fn places(count: usize, room: Rect) -> Vec<Rect> {
    let size = |columns: usize| {
        let (columns, rows) = (columns as f32, count.div_ceil(columns) as f32);
        let wide = (room.width() - BETWEEN * (columns - 1.0)) / columns;
        let high = (room.height() - BETWEEN * (rows - 1.0)) / rows;
        vec2(wide.min(MOST.0), high.min(MOST.1).min(wide * 0.9))
    };
    let best = (1..=count).max_by(|one, other| size(*one).y.total_cmp(&size(*other).y));
    let Some(columns) = best else { return Vec::new() };
    let one = size(columns);
    let long = |count: usize, one: f32| count as f32 * one + (count as f32 - 1.0) * BETWEEN;
    let top = room.center().y - 0.5 * long(count.div_ceil(columns), one.y);
    let place = |number: usize| {
        let (row, column) = (number / columns, number % columns);
        // The last row can have fewer, and is in the middle as well.
        let beside = (count - row * columns).min(columns);
        let left = room.center().x - 0.5 * long(beside, one.x);
        let (x, y) = (left + column as f32 * (one.x + BETWEEN), top + row as f32 * (one.y + BETWEEN));
        rect(x.round(), y.round(), one.x.floor(), one.y.floor())
    };
    (0..count).map(place).collect()
}

/// The one so many further, or the first if none is marked yet. At the ends it stays.
fn beside(marked: Option<usize>, by: isize, count: usize) -> Option<usize> {
    let Some(marked) = marked else { return (count > 0).then_some(0) };
    Some(marked.checked_add_signed(by).filter(|new| *new < count).unwrap_or(marked))
}

/// Says which one somebody has clicked, or marked with the arrows and taken with Enter. Nothing if there are none.
pub fn show(ui: &mut Ui, room: Rect, desktop: &mut Desktop) -> Option<WindowId> {
    let places = places(desktop.windows.len(), room);
    let scale = ui.ctx.pixels_per_point();
    let shown = |place: &Rect| ((place.width() * scale) as u32, (place.height() * scale) as u32);
    let watched = desktop.windows.iter().zip(&places).map(|(window, place)| (window.id, shown(place)));
    desktop.watch(watched.collect());
    let mut chosen = None;
    let id = ui.name("marked");
    let mut marked: Option<usize> = ui.ctx.get(id);
    marked = marked.filter(|marked| *marked < places.len());
    let columns = places.iter().take_while(|place| place.min.y <= places[0].min.y).count();
    for (key, x, y) in [(Key::Left, -1, 0), (Key::Right, 1, 0), (Key::Up, 0, -1), (Key::Down, 0, 1)] {
        while ui.ctx.input.take_key(key) {
            marked = beside(marked, x + y * columns.cast_signed(), places.len());
        }
    }
    if let Some(marked) = marked
        && ui.ctx.input.take_key(Key::Enter)
    {
        chosen = desktop.windows.get(marked).map(|window| window.id);
    }
    ui.ctx.set(id, marked);
    for (number, (window, place)) in desktop.windows.iter().zip(&places).enumerate() {
        panel(ui, *place, 16.0);
        if marked == Some(number) {
            let accent = ui.ctx.theme.accent;
            ui.painter().stroke(place.expand(2.0), 18.0, 3.0, accent);
        }
        let inner = place.shrink(4.0);
        if button(ui, ("window", window.id.0), inner, false).clicked {
            chosen = Some(window.id);
        }
        let picture = Rect::from_min_max(place.min + vec2(PAD, PAD), place.max - vec2(PAD, ROW + 2.0));
        show_window(ui, picture, (window.id, &window.program), 48.0, desktop);
        let title = layout_line(ui, &window.title, &TITLE, place.width() - 2.0 * PAD);
        let ink = ui.surface.text();
        let left = place.center().x - 0.5 * title.size.x;
        ui.painter().text(vec2(left.round(), (place.max.y - 0.5 * ROW - 0.5 * title.size.y).round()), &title, ink);
    }
    chosen
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::{beside, places};

    #[test]
    fn the_arrows_go_from_one_to_the_next() {
        assert_eq!(beside(None, 1, 0), None);
        assert_eq!(beside(None, 1, 3), Some(0));
        assert_eq!(beside(Some(0), 2, 3), Some(2));
        assert_eq!([beside(Some(2), 1, 3), beside(Some(0), -1, 3)], [Some(2), Some(0)]);
    }

    #[test]
    fn windows_lie_beside_each_other_and_fill_the_room() {
        let room = rect(0.0, 0.0, 1000.0, 500.0);
        assert!(places(0, room).is_empty());
        for count in 1..40 {
            let all = places(count, room);
            assert_eq!(all.len(), count);
            assert!(all.iter().all(|one| room.expand(1.0).contains_rect(*one) && one.width() > 60.0), "{all:?}");
            assert!(all.iter().enumerate().all(|(at, one)| all[..at].iter().all(|other| !one.intersects(*other))));
        }
    }
}
