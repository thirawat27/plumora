//! What a program puts on its button: how much of something is new, how far something is, and that it calls.

use alovira::{Color, Corners, Rect, TextStyle, Ui, Weight, rect};
use plumora_look::link::Badge;
use plumora_look::{CALLS, Desktop, layout};

const COUNT: TextStyle = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
const HIGH: f32 = 16.0;
const DOT: f32 = 10.0;

/// Of the program that a button stands for. Programs do not all write their names in the same way.
pub fn of<'a>(program: &str, badges: &'a [Badge], desktop: &Desktop) -> Option<&'a Badge> {
    badges.iter().find(|badge| {
        badge.program == program || desktop.programs.of_window(&badge.program).is_some_and(|it| it.id == program)
    })
}

/// At the end of the icon that is above, where nothing else is.
pub fn show(ui: &mut Ui, icon: Rect, badge: &Badge, is_mirrored: bool) {
    let ground = if badge.calls { CALLS } else { ui.ctx.theme.accent };
    let area = icon.expand(4.0);
    let at = |wide: f32| if is_mirrored { area.min.x } else { area.max.x - wide };
    if let Some(count) = badge.count {
        let text = layout(ui, &text(count), &COUNT, None);
        let wide = (text.size.x + 8.0).max(HIGH);
        let place = rect(at(wide), area.min.y, wide, HIGH);
        ui.painter().fill(place, Corners::Capsule, ground);
        ui.painter().text_centered(place, &text, ground.contrasting(), 1.0);
    } else if badge.calls {
        ui.painter().fill(rect(at(DOT), area.min.y + 1.0, DOT, DOT), Corners::Capsule, ground);
    }
    if let Some(done) = badge.done {
        let place = rect(icon.min.x, icon.max.y - 3.0, icon.width(), 5.0);
        // It lies on the icon, whatever color that has.
        ui.painter().fill(place, Corners::Capsule, Color::BLACK.fade(0.55));
        let inner = place.shrink(1.0);
        let long = (inner.width() * f32::from(done) / 100.0).max(3.0);
        let left = if is_mirrored { inner.max.x - long } else { inner.min.x };
        let full = rect(left, inner.min.y, long, inner.height());
        ui.painter().fill(full, Corners::Capsule, ground.lerp(Color::WHITE, 0.3));
    }
}

/// There is no room for more, and nobody counts them.
fn text(count: u32) -> String {
    if count > 99 { "99+".into() } else { count.to_string() }
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn a_large_number_is_short() {
        assert_eq!([text(1), text(99), text(100), text(u32::MAX)], ["1", "99", "99+", "99+"]);
    }
}
