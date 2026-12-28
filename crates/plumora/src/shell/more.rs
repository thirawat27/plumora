//! What a small bar above or below without programs says beside its parts, as there is room for it: the window in
//! front, the next appointment of the day, the network and how loud it is.

use super::bar::percent;
use super::*;
use crate::bars::{Bar, Part};

/// The most that a name takes.
const NAME: f32 = 260.0;
/// Below this length a bar has no room for more than its parts.
const LONG: f32 = 1200.0;

fn name_style() -> TextStyle {
    TextStyle::new(15.0).max_lines(1)
}

impl Shell {
    /// Whether this bar says more than its parts. One with programs is full of them.
    pub(super) fn tells_more(&self) -> bool {
        let bar = self.bar_now();
        let has_room = || self.place_of_bar(self.here, &bar).width() / bar.zoom() >= LONG;
        self.is_one_line() && !bar.parts.has(Part::Programs) && has_room()
    }

    /// Whether some bar has the name of the window in front.
    pub fn names_front(&self) -> bool {
        let of = |bar: &Bar| bar.zoom() < 0.9 && !bar.edge.is_upright() && bar.parts.has(Part::Spaces);
        self.outputs.iter().any(|output| self.bars_on(output.number).iter().any(of))
            || self.style.bars().iter().any(of)
    }

    fn front(&self) -> Option<&Window> {
        self.windows_here().find(|window| window.active && !window.hidden).filter(|_| self.tells_more())
    }

    pub(super) fn width_of_front(&self, ui: &mut Ui) -> Option<f32> {
        let window = self.front()?;
        let name = name_of(window, &self.app_of(window)).to_string();
        Some(44.0 + width_of(ui, &name, &name_style(), NAME) + 8.0)
    }

    /// The window in front, with the icon of its program.
    pub(super) fn show_front(&self, ui: &mut Ui, place: Rect) {
        let Some(window) = self.front() else { return };
        let app = self.app_of(window);
        let icon = rect(place.min.x + 10.0, place.center().y - 13.0, 26.0, 26.0);
        show_icon(ui, self.turn(place, icon), &app);
        let text = rect(place.min.x + 44.0, place.min.y, place.width() - 44.0, place.height());
        let color = ui.surface.text();
        self.write(ui, self.turn(place, text), name_of(window, &app), name_style(), color);
    }

    pub(super) fn width_of_plan(&self, ui: &mut Ui) -> Option<f32> {
        let (time, title) = self.next_plan().filter(|_| self.tells_more())?;
        let time = width_of(ui, &time, &name_style().weight(Weight::Bold), 120.0);
        Some(43.0 + time + 8.0 + width_of(ui, &title, &name_style(), NAME) + 12.0)
    }

    /// The next appointment of the day, which opens the panel with the month.
    pub(super) fn show_plan_on_bar(&mut self, ui: &mut Ui, place: Rect) {
        let Some((time, title)) = self.next_plan() else { return };
        let r = spot(ui, "bar plan", place, false);
        told::tell(ui, (r.id, r.rect), Role::Button, &format!("{time} {title}"), |node| node);
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let sign = self.turn(place, rect(place.min.x + 10.0, place.min.y, 24.0, place.height()));
        ui.painter().icon(sign.center(), 20.0, icons::CALENDAR, accent);
        let style = name_style().weight(Weight::Bold);
        let long = width_of(ui, &time, &style, 120.0);
        let side = if self.language.starts_right() { 1.0 } else { 0.0 };
        let of_time = self.turn(place, rect(place.min.x + 43.0, place.min.y, long, place.height()));
        draw_text(ui, of_time, &time, style, color, side);
        let left = 43.0 + long + 8.0;
        let text = rect(place.min.x + left, place.min.y, place.width() - left - 12.0, place.height());
        draw_text(ui, self.turn(place, text), &title, name_style(), color, side);
        if r.clicked {
            self.toggle(View::Quick);
        }
    }

    /// What stands beside the signs of the network and of the sound.
    pub(super) fn beside_signs(&self) -> [String; 2] {
        if !self.tells_more() {
            return Default::default();
        }
        let sound = if self.muted { String::new() } else { percent(self.volume) };
        [self.network_state().to_string(), sound]
    }
}
