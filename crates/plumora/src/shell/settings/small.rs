//! The desktop in small, or a part of it as large as it is. Its bars are drawn by the same code as the real ones.

use super::looks::PAPERS;
use super::*;
use crate::bars::{Bar, Edge, Part};
use crate::shell::bars::Rail;
use alovira::Transform;

/// How high the whole desktop is on a page.
pub(super) const DESKTOP: f32 = 172.0;
/// The part of it on which a form for the date is seen.
pub(super) const CORNER: f32 = 196.0;

impl Shell {
    /// The screen whose bars a page shows: this one, unless it has none.
    pub(super) fn screen_to_show(&self) -> u32 {
        let has_bars = |screen: &u32| !self.bars_on(*screen).is_empty();
        let mut others = self.outputs.iter().map(|output| output.number);
        Some(self.here).filter(has_bars).or_else(|| others.find(has_bars)).unwrap_or(self.here)
    }

    /// The whole desktop in the middle of a row, with all of its bars. Tells where they are, and the desktop.
    pub(super) fn show_small(&mut self, ui: &mut Ui, row: Rect, screen: u32) -> (Rect, Vec<(Edge, Rect)>) {
        let size = self.size_of(screen);
        if size.x <= 0.0 || size.y <= 0.0 {
            return (row, Vec::new());
        }
        let scale = (row.width() / size.x).min(DESKTOP / size.y);
        let area = Rect::from_center_size(row.center(), size * scale);
        (area, self.draw_desktop(ui, area, screen, Vec2::ZERO, scale))
    }

    pub(super) fn bar_preview(&mut self, ui: &mut Ui, row: Rect) {
        let screen = self.screen_to_show();
        self.show_small(ui, row, screen);
        self.follow_small_clock(ui);
    }

    /// The part of the desktop with the date whose form is chosen, as large as it is there.
    pub(super) fn date_preview(&mut self, ui: &mut Ui, area: Rect) {
        let screen = self.screen_to_show();
        let size = self.size_of(screen);
        let ends = |at_end: bool| if at_end { 1.0 } else { 0.0 };
        let is_mirrored = self.language.starts_right();
        // The large clock stands in the lower corner.
        let mut at = vec2(ends(!is_mirrored), 1.0);
        let bars = self.bars_on(screen);
        let with_clock = bars.iter().find_map(|bar| Some((bar.edge, bar.parts.place_of(Part::Clock)?.0)));
        if let Some((edge, group)) = with_clock.filter(|_| self.settings.list != Some(Act::DateForm)) {
            let along = group as f32 / 2.0;
            at = match edge {
                Edge::Left | Edge::Right => vec2(ends(edge == Edge::Right), along),
                _ => vec2(if is_mirrored { 1.0 - along } else { along }, ends(edge == Edge::Bottom)),
            };
        }
        let from = vec2((size.x - area.width()).max(0.0) * at.x, (size.y - area.height()).max(0.0) * at.y);
        self.draw_desktop(ui, area, screen, from, 1.0);
        self.follow_small_clock(ui);
    }

    pub(super) fn follow_small_clock(&self, ui: &mut Ui) {
        let rest = if self.style.seconds { Now::rest_of_second() } else { Now::read().rest() };
        ui.ctx.request_repaint_after(rest);
    }

    /// Draws a screen from this point on, so many times as large. Nothing on it can be used. Tells where its bars
    /// are.
    fn draw_desktop(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        screen: u32,
        from: Vec2,
        scale: f32,
    ) -> Vec<(Edge, Rect)> {
        let size = self.size_of(screen);
        if size.x <= 0.0 || size.y <= 0.0 {
            return Vec::new();
        }
        self.small_paper(
            ui,
            area,
            rect(
                from.x / size.x,
                from.y / size.y,
                area.width() / scale / size.x,
                area.height() / scale / size.y,
            ),
        );
        let there =
            |place: Rect| Rect::from_min_size(area.min + (place.min - from) * scale, place.size() * scale);
        let drawn = |ui: &mut Ui, name: Id, place: Rect, zoom: f32, draw: &mut dyn FnMut(&mut Ui, Rect)| {
            let to = there(place);
            ui.at(name, to, |ui| {
                let transform = Transform::scale(scale * zoom).around(Vec2::ZERO);
                let inside = Rect::from_min_size(to.min, place.size() / zoom);
                ui.clipped(area, |ui| ui.transformed(transform, |ui| draw(ui, inside)));
            });
        };
        if self.style.clock {
            let (width, height) = self.size(View::Clock);
            let clock = vec2(width as f32, height as f32);
            let corner = self.corner_of_desk(screen) + self.thing_corner(crate::things::CLOCK, screen);
            let place = Rect::from_min_size(corner, clock);
            let bright = self.bright;
            drawn(ui, Id::new("small clock"), place, 1.0, &mut |ui, area| self.write_clock(ui, area, bright));
        }
        // What the real ones know of their places stays as it is.
        let before = (self.here, self.bars.now);
        let sounds = std::mem::take(&mut self.bars.sounds);
        let places = std::mem::take(&mut self.places);
        let extras = std::mem::take(&mut self.extras.places);
        let signs = self.begin_small_tray();
        self.here = screen;
        let mut all = Vec::new();
        for bar in self.bars_on(screen) {
            self.bars.now = bar.edge;
            let place = self.place_of_bar(screen, &bar);
            ui.reachable(false, |ui| {
                drawn(ui, Id::new(("small bar", bar.edge)), place, bar.zoom(), &mut |ui, area| {
                    self.draw_bar(ui, area, &bar);
                });
            });
            all.push((bar.edge, there(place.shrink(MARGIN * bar.zoom()))));
        }
        self.end_small_tray(ui, signs);
        (self.here, self.bars.now) = before;
        (self.bars.sounds, self.places, self.extras.places) = (sounds, places, extras);
        all
    }

    /// The bar in the place of its view.
    fn draw_bar(&mut self, ui: &mut Ui, view: Rect, bar: &Bar) {
        let place = view.shrink(MARGIN);
        let corners = self.style.corners as f32 * 4.0 / 3.0;
        ui.painter().shadow(place, corners, 10.0, Color::BLACK.fade(0.18));
        // Frosted glass is drawn on a solid ground.
        let solid = if self.style.frosted { 1.0 } else { self.style.solid as f32 / 100.0 };
        let ground = crate::look::ground(self.dark).fade(solid);
        ui.painter().fill(place, corners, ground);
        if let Some(glass) = self.glass(View::Bar, view.size() * bar.zoom()) {
            glass.paint(ui, place, corners);
        }
        rim(ui, place, corners, self.dark);
        self.show_parts(ui, bar, Rail::of(bar, place));
    }

    /// This part of the wallpaper, in fractions of the screen.
    fn small_paper(&self, ui: &mut Ui, area: Rect, part: Rect) {
        let usual = if self.dark { "plumora-dark" } else { "plumora-light" };
        let chosen = self.style.picture.as_ref().and_then(|path| path.file_stem()?.to_str());
        let name = PAPERS.into_iter().find(|name| Some(*name) == chosen).unwrap_or(usual);
        if let Some(color) = self.style.ground {
            ui.painter().fill(area, 14.0, Color::hex(color));
        } else if let Some(paper) =
            picture(ui, &Path::new("/usr/share/plumora/papers").join(format!("{name}.png")))
        {
            ui.painter().image_part(area, 14.0, paper, part, Color::WHITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alovira::context::{Context, Viewport};
    use alovira::input::Event;

    #[test]
    fn the_small_bars_stand_as_the_real_ones_and_do_nothing() {
        let mut shell = Shell { screen: (1366, 768), language: Language::new(0), ..Default::default() };
        shell.style.bar_above = Edge::Left as usize;
        shell.style.more_bars = crate::bars::read_bars("top size=88");
        shell.places.insert((0, Edge::Left), Vec::new());
        shell.bars.sounds.insert((0, Edge::Left), Rect::ZERO);
        let mut ctx = Context::default();
        let mut seen = (Rect::ZERO, Vec::new());
        for events in [
            vec![],
            // Where the start menu is on the bar at the left.
            vec![Event::PointerMoved(vec2(155.0, 25.0))],
            vec![Event::PointerDown],
            vec![Event::PointerUp],
        ] {
            ctx.theme = theme(&shell);
            _ = ctx.run(Viewport::new(vec2(600.0, 200.0), 1.0), 0.0, events, |ctx| {
                Ui::root(ctx, |ui| seen = shell.show_small(ui, rect(0.0, 0.0, 600.0, DESKTOP), 0));
            });
        }
        let (desktop, bars) = seen;
        let scale = desktop.height() / 768.0;
        assert_eq!(bars.iter().map(|(edge, _)| *edge).collect::<Vec<_>>(), [Edge::Left, Edge::Top]);
        let [(_, left), (_, top)] = bars[..] else { panic!("two bars") };
        assert!((left.width() - 56.0 * scale).abs() < 0.5 && (top.height() - 88.0 * scale).abs() < 0.5);
        // The second one begins beside the first one.
        assert!(top.min.x > left.max.x && top.max.x < desktop.max.x);
        assert!(shell.open.is_none() && shell.wishes.is_empty());
        assert_eq!((shell.places.len(), shell.bars.sounds.len()), (1, 1));
    }
}
