//! What all cards have in common.

use alovira::access::{AccessNode, Role};
use alovira::text::TextLayout;
use alovira::{Color, Corners, Icon, Rect, ResponseExt, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{Desktop, button, layout, told_heading, told_text};

pub const CORNERS: f32 = 20.0;
/// Between the edge of a card and what is in it.
pub const PAD: f32 = 16.0;
/// A button with only a sign.
pub const SMALL: f32 = 32.0;

pub const TITLE: TextStyle = TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1);
pub const NAME: TextStyle = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);
pub const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);

/// With the sign and the name of a card, and what comes after it.
pub const HEAD: f32 = 46.0;
const SIGN: f32 = 17.0;

pub struct Card<'a> {
    pub desktop: &'a mut Desktop,
    pub area: Rect,
    pub is_mirrored: bool,
}

impl Card<'_> {
    pub fn say(&self, english: &str) -> String {
        self.desktop.words.say(english).to_string()
    }

    /// Something in an area, measured from the side at which lines begin.
    pub fn place(&self, area: Rect, from: f32, top: f32, wide: f32, high: f32) -> Rect {
        let left = if self.is_mirrored { area.max.x - from - wide } else { area.min.x + from };
        rect(left, area.min.y + top, wide, high)
    }

    /// Without its edges.
    pub fn inner(&self) -> Rect {
        let (wide, high) = (self.area.width() - 2.0 * PAD, self.area.height() - 2.0 * PAD);
        self.place(self.area, PAD, PAD, wide.max(1.0), high.max(1.0))
    }

    /// One line at the beginning of a place, in its middle from top to bottom. Says how wide it is.
    pub fn text(&self, ui: &mut Ui, place: Rect, text: &str, style: &TextStyle, ink: Color) -> f32 {
        line(ui, place, text, (style, ink), if self.is_mirrored { 1.0 } else { 0.0 })
    }

    pub fn text_in(&self, ui: &mut Ui, place: Rect, text: &str, style: &TextStyle, ink: Color) {
        line(ui, place, text, (style, ink), 0.5);
    }

    /// The same at the end of it.
    pub fn text_at_end(&self, ui: &mut Ui, place: Rect, text: &str, style: &TextStyle, ink: Color) -> f32 {
        line(ui, place, text, (style, ink), if self.is_mirrored { 0.0 } else { 1.0 })
    }

    /// What the card is about.
    pub fn head(&self, ui: &mut Ui, icon: Icon, title: &str) {
        let line = self.place(self.area, PAD, 11.0, self.area.width() - 2.0 * PAD, 26.0);
        let (accent, ink) = (ui.ctx.theme.accent, ui.surface.text());
        let sign = self.place(line, 0.0, 0.0, SIGN, line.height());
        ui.painter().icon(sign.center(), SIGN, icon, accent);
        let text = self.place(line, SIGN + 9.0, 0.0, line.width() - SIGN - 9.0, line.height());
        self.text(ui, text, title, &TITLE, ink);
        told_heading(ui, "head", line, title);
    }

    /// A button with only a sign. Says whether it was clicked.
    pub fn sign(&self, ui: &mut Ui, place: Rect, (icon, size): (Icon, f32), tip: &str, ink: Color) -> bool {
        let response = button(ui, ("sign", tip), place, false);
        ui.painter().icon(place.center(), size, icon, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Button, place, tip));
        response.tooltip(ui, tip).clicked
    }

    /// Where there is nothing to show.
    pub fn nothing(&self, ui: &mut Ui, place: Rect, icon: Icon, text: &str) {
        let quiet = ui.surface.secondary();
        let words = layout(ui, text, &NAME, Some(place.width()));
        let high = 34.0 + 8.0 + words.size.y;
        let top = (place.center().y - high / 2.0).round();
        ui.painter().icon(vec2(place.center().x.round(), top + 17.0), 30.0, icon, quiet.fade(0.55));
        ui.painter().text(middle(place, top + 42.0, &words), &words, quiet);
        told_text(ui, "nothing", place, text);
    }

    /// How much of something is used, from the side at which lines begin.
    pub fn bar(&self, ui: &mut Ui, place: Rect, part: f32, color: Color) {
        let ground = ui.surface.fill();
        ui.painter().fill(place, Corners::Capsule, ground);
        let part = part.clamp(0.0, 1.0);
        if part > 0.0 {
            // So short that it is a dot, it is still round.
            let wide = (place.width() * part).max(place.height());
            ui.painter().fill(self.place(place, 0.0, 0.0, wide, place.height()), Corners::Capsule, color);
        }
    }
}

fn middle(place: Rect, top: f32, text: &TextLayout) -> alovira::Vec2 {
    vec2((place.center().x - text.size.x / 2.0).round(), top.round())
}

/// As much of a text as there is room for. `at` is 0 at the left side, and 1 at the right one.
fn line(ui: &mut Ui, place: Rect, text: &str, (style, ink): (&TextStyle, Color), at: f32) -> f32 {
    // With a width one that is read from the right would be as wide as that.
    let whole = layout(ui, text, style, None);
    let fits = whole.size.x <= place.width();
    let text = if fits { whole } else { layout(ui, text, style, Some(place.width())) };
    let left = place.min.x + at * (place.width() - text.size.x);
    ui.painter().text(vec2(left.round(), (place.center().y - 0.5 * text.size.y).round()), &text, ink);
    text.size.x
}
