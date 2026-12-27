//! What stands beside the icon of a program on the bar: how many messages of it are new, how far something is,
//! and that it needs the person.

use super::*;

/// What needs the person, here and on a message that is urgent.
pub(super) const URGENT: Color = Color::hex(0xC93A3A);

impl Shell {
    /// Only the first window of a program has it.
    pub(super) fn show_badge(&self, ui: &mut Ui, icon: Rect, app: &App, window: Option<&Window>) {
        if !self.style.message_counts {
            return;
        }
        let first = self.windows_here().find(|other| app.owns(&other.app)).map(|first| first.number);
        if first.is_some() && first != window.map(|window| window.number) {
            return;
        }
        let sign = self.notices.signs.iter().find(|(name, _)| *name == app.id).map(|(_, sign)| sign);
        // The program knows best how many there are.
        let count =
            sign.and_then(|sign| sign.count()).unwrap_or_else(|| self.notices.count_new(&app.id) as u32);
        let is_urgent = sign.is_some_and(|sign| sign.is_urgent);
        let ground = if is_urgent { URGENT } else { ui.ctx.theme.accent };
        let area = icon.expand(4.0);
        if count > 0 {
            let text = count_text(count);
            let style = TextStyle::new(10.5).weight(Weight::Bold).max_lines(1);
            let width = (width_of(ui, &text, &style, 40.0) + 8.0).max(16.0);
            let place = self.turn(area, rect(area.max.x - width, area.min.y, width, 16.0));
            ui.painter().fill(place, Corners::Capsule, ground);
            write(ui, place, &text, style, ground.contrasting(), 0.5);
        } else if is_urgent {
            let place = self.turn(area, rect(area.max.x - 11.0, area.min.y + 1.0, 10.0, 10.0));
            ui.painter().fill(place, Corners::Capsule, ground);
        }
        if let Some(part) = sign.and_then(|sign| sign.part()) {
            let place = rect(icon.min.x, icon.max.y - 3.0, icon.width(), 5.0);
            // It lies on the icon, whatever color that has.
            ui.painter().fill(place, Corners::Capsule, Color::BLACK.fade(0.55));
            let inner = place.shrink(1.0);
            let full = rect(inner.min.x, inner.min.y, (inner.width() * part).max(3.0), inner.height());
            ui.painter().fill(self.turn(inner, full), Corners::Capsule, ground.lerp(Color::WHITE, 0.3));
        }
    }
}

/// Nobody counts more than these, and there is no room for them.
pub(super) fn count_text(count: u32) -> String {
    if count > 99 { "99+".to_string() } else { count.to_string() }
}
