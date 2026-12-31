//! A large clock on the wallpaper, with the date below it.

use std::time::Duration;

use alovira::access::{AccessNode, Role};
use alovira::{Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{Desktop, hours, layout_line, words};

use crate::ink::write;
use plumora_look::Light;

const TIME: TextStyle = TextStyle::new(68.0).weight(Weight::Semibold).line_height(1.28).max_lines(1);
const DATE: TextStyle = TextStyle::new(17.0).weight(Weight::Medium).max_lines(1);
/// From the edges of the screen.
const AWAY: f32 = 30.0;

/// It stands at the top, at the other end than the icons. Says how much room it takes.
pub fn draw(ui: &mut Ui, room: Rect, light: &Light, desktop: &Desktop) -> Rect {
    let words = &desktop.words;
    let now = words::now();
    // A little after the next minute has begun.
    ui.ctx
        .request_repaint_after(Duration::from_millis(60_050 - 1000 * now.second().clamp(0, 59).unsigned_abs() as u64));
    let time = words.time(now.time(), hours(&desktop.settings, words), false);
    let date = words.long_date(now.date());
    let most = (room.width() - 2.0 * AWAY).max(1.0);
    let lines = [layout_line(ui, &time, &TIME, most), layout_line(ui, &date, &DATE, most)];
    let (wide, high) = (lines[0].size.x.max(lines[1].size.x), lines[0].size.y + lines[1].size.y);
    let left = if words.is_from_right() { room.min.x + AWAY } else { room.max.x - AWAY - wide };
    let place = rect(left, room.min.y + AWAY - 16.0, wide, high);
    let lightness = light.under(place, ui.area());
    let mut top = place.min.y;
    for line in &lines {
        let left = if words.is_from_right() { place.min.x } else { place.max.x - line.size.x };
        write(ui, vec2(left.round(), top.round()), line, lightness);
        top += line.size.y;
    }
    let id = ui.name("clock");
    ui.describe(|| AccessNode::new(id, Role::Label, place, format!("{time}, {date}")));
    place.expand(8.0)
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::text::TextEngine;
    use alovira::{Context, Ui};
    use plumora_look::{Desktop, layout_line};

    use super::{DATE, draw};
    use plumora_look::Light;

    #[test]
    fn it_takes_no_more_room_than_its_letters() {
        let mut ctx = Context::new(TextEngine::new());
        ctx.run(Viewport::new(alovira::vec2(1000.0, 600.0), 1.0), 0.0, [], |ctx| {
            Ui::root(ctx, |ui| {
                let place = draw(ui, ui.area(), &Light::default(), &Desktop::new(&[]));
                assert!(place.width() < 600.0 && place.max.x < 1000.0, "{place:?}");
                // A line that is read from the right as well.
                let wide = layout_line(ui, "الخميس، 31 ديسمبر 2026", &DATE, 900.0).size.x;
                assert!((50.0..400.0).contains(&wide), "{wide}");
            });
        });
    }
}
