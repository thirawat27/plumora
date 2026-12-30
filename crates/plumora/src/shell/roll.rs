//! What does not fit, and can be rolled.

use super::*;

/// Over which way it dissolves where there is more.
pub const FADE: f32 = 22.0;

/// Shows what may be higher than the room, from here on. Where there is more, it dissolves at that edge and a
/// bar beside it says how much. Alovira shows its own bar only while something moves, so nobody would know
/// before that.
pub fn roll<R>(ui: &mut Ui, scroll: &Scroll, high: f32, content: impl FnOnce(&mut Ui) -> R) -> R {
    let (corner, wide) = (ui.cursor(), ui.available_width());
    let scroll = scroll.clone().height(high).fade(FADE, FADE);
    let (result, all) = scroll.show(ui, |ui| {
        let (id, area) = (ui.id(), ui.area());
        let placed = ui.at(id, area, content);
        ui.reserve(placed.rect.size());
        (placed.inner, placed.rect)
    });
    show_rest(ui, rect(corner.x, corner.y, wide, high), all.min.y, all.height());
    result
}

/// Rolls until the line that begins at `top` is seen, and no further.
pub fn roll_to(ui: &mut Ui, scroll: &Scroll, view: Rect, top: f32, high: f32) {
    let now = scroll.offset(ui).y;
    let wanted = now.min(top).max(top + high - view.height());
    if wanted != now {
        scroll.scroll_to(ui, vec2(0.0, wanted));
    }
}

/// The bar of what begins at `top` and is so high, of which only the view is seen.
pub fn show_rest(ui: &mut Ui, view: Rect, top: f32, high: f32) {
    if let Some(bar) = rest(view, view.min.y - top, high) {
        let color = Color::BLACK.alpha(0.2).lerp(Color::WHITE.alpha(0.26), ui.surface.darkness);
        ui.painter().fill(bar, 2.0, color);
    }
}

/// Where the bar stands: below that of Alovira, which grows out of it.
fn rest(view: Rect, by: f32, high: f32) -> Option<Rect> {
    let (more, track) = (high - view.height(), view.height() - 12.0);
    if more <= 1.0 || track < 8.0 {
        return None;
    }
    let length = (view.height() / high * track).clamp(track.min(28.0), track);
    let top = view.min.y + 6.0 + (track - length) * (by / more).clamp(0.0, 1.0);
    Some(rect(view.max.x - 8.0, top, 4.0, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_says_where_there_is_more() {
        let view = rect(10.0, 20.0, 300.0, 212.0);
        assert_eq!(rest(view, 0.0, 212.0), None);
        let (first, last) = (rest(view, 0.0, 424.0).unwrap(), rest(view, 212.0, 424.0).unwrap());
        assert_eq!((first.min.y, first.height()), (26.0, 100.0));
        assert_eq!((last.max.y, last.max.x), (226.0, 306.0));
        // Of very much there is still a piece that can be seen, also while it is rolled too far.
        assert_eq!(rest(view, -30.0, 90_000.0).unwrap().height(), 28.0);
        assert_eq!(rest(view, 95_000.0, 90_000.0).unwrap().max.y, 226.0);
    }
}
