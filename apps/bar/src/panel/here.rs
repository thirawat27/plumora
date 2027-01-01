//! What all parts of the panel have in common.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Icon, Rect, ResponseExt, Slider, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_look::link::Act;
use plumora_look::{Desktop, button, layout, spot};

use crate::status::open_settings;

/// Between the edge of a card and what is in it.
pub const PAD: f32 = 10.0;
/// Beside a column, for its bar.
pub const BAR: f32 = 10.0;
/// A button with only an icon.
pub const SMALL: f32 = 34.0;
/// A row with a slider.
pub const ROW: f32 = 42.0;

pub const NAME: TextStyle = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);
pub const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);

pub struct Here<'a> {
    pub desktop: &'a mut Desktop,
    pub is_mirrored: bool,
    /// Something else comes to the front, so the panel closes.
    pub is_done: bool,
}

impl Here<'_> {
    pub fn say(&self, english: &str) -> String {
        self.desktop.words.say(english).to_string()
    }

    pub fn fill(&self, english: &str, values: &[(&str, &str)]) -> String {
        self.desktop.words.fill(english, values)
    }

    pub fn act(&mut self, act: Act) {
        self.desktop.act(act);
    }

    pub fn open_settings(&mut self, page: &str) {
        open_settings(page, self.desktop);
        self.is_done = true;
    }

    /// Something in an area, measured from the side at which lines begin.
    pub fn place(&self, area: Rect, from: f32, top: f32, wide: f32, high: f32) -> Rect {
        let left = if self.is_mirrored { area.max.x - from - wide } else { area.min.x + from };
        rect(left, area.min.y + top, wide, high)
    }

    /// One line at the beginning of a place, in its middle from top to bottom.
    pub fn text(&self, ui: &mut Ui, place: Rect, text: &str, style: &TextStyle, ink: Color) {
        line(ui, place, text, (style, ink), if self.is_mirrored { 1.0 } else { 0.0 });
    }

    /// The same in the middle.
    pub fn text_in(&self, ui: &mut Ui, place: Rect, text: &str, style: &TextStyle, ink: Color) {
        line(ui, place, text, (style, ink), 0.5);
    }

    /// A button with only an icon. Says whether it was clicked.
    pub fn sign(&self, ui: &mut Ui, place: Rect, icon: Icon, tip: &str) -> bool {
        let ink = ui.surface.text();
        self.sign_in(ui, place, (icon, 18.0), tip, ink)
    }

    pub fn sign_in(&self, ui: &mut Ui, place: Rect, (icon, size): (Icon, f32), tip: &str, ink: Color) -> bool {
        let response = button(ui, ("sign", tip), place, false);
        ui.painter().icon(place.center(), size, icon, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Button, place, tip));
        response.tooltip(ui, tip).clicked
    }

    /// The way to the page of the settings that has more of it.
    pub fn more(&mut self, ui: &mut Ui, place: Rect, page: &str) {
        let icon = if self.is_mirrored { icons::CHEVRON_LEFT } else { icons::CHEVRON_RIGHT };
        let (tip, ink) = (self.say("Open in the settings"), ui.surface.secondary());
        if ui.keyed(page, |ui| self.sign_in(ui, place, (icon, 15.0), &tip, ink)).inner {
            self.open_settings(page);
        }
    }

    /// Says where it stands now, whether that is new, and whether nobody holds it.
    pub fn slider(&self, ui: &mut Ui, place: Rect, name: &str, now: u32, most: u32) -> (u32, bool, bool) {
        let mut to = now.min(most);
        let id = ui.name(("place", name));
        let slider = Slider::new(name, &mut to, 0..=most.max(1)).width(place.width());
        let response = ui.at(id, place, |ui| ui.add(slider)).inner;
        spot(ui, &response, true);
        (to, response.changed, !response.held)
    }
}

/// As much of a text as there is room for. `at` is 0 at the left side, and 1 at the right one.
pub fn line(ui: &mut Ui, place: Rect, text: &str, (style, ink): (&TextStyle, Color), at: f32) {
    // With a width one that is read from the right would be as wide as that.
    let whole = layout(ui, text, style, None);
    let fits = whole.size.x <= place.width();
    let text = if fits { whole } else { layout(ui, text, style, Some(place.width())) };
    let left = place.min.x + at * (place.width() - text.size.x);
    ui.painter().text(vec2(left.round(), (place.center().y - 0.5 * text.size.y).round()), &text, ink);
}
