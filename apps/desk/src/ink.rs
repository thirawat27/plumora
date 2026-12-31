//! Letters that can be read on every wallpaper.

use std::sync::Arc;

use alovira::text::TextLayout;
use alovira::{Color, Ui, Vec2, rect, vec2};

/// What is lighter than this gets dark letters.
const LIGHT: f32 = 0.66;

/// White on what is dark and dark on what is light, with a soft light of the other kind around each line, for wallpapers
/// that are both.
pub fn write(ui: &mut Ui, origin: Vec2, text: &Arc<TextLayout>, lightness: f32) {
    let is_light = lightness > LIGHT;
    let (ink, around, below) = if is_light {
        (Color::hex(0x191A26), Color::WHITE.alpha(0.34), Color::WHITE.alpha(0.5))
    } else {
        (Color::WHITE, Color::rgba(0.0, 0.0, 0.0, 0.26), Color::rgba(0.0, 0.0, 0.0, 0.55))
    };
    for line in &text.lines {
        let place = rect(origin.x + line.rect.min.x, origin.y + line.rect.min.y, line.rect.width(), line.rect.height());
        if place.width() > 0.0 {
            ui.painter().shadow(place.shrink(place.height() * 0.2), 5.0, place.height() * 0.4, around);
        }
    }
    ui.painter().text(origin + vec2(0.0, 1.0), text, below);
    ui.painter().text(origin, text, ink);
}
