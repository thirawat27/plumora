//! The small parts that all views are made of.

use alovira::input::Key;
use alovira::{Color, Corners, Cursor, Mask, Motion, Outline, Rect, Response, Sense, Ui, vec2};
use plumora_surface::Area;

use crate::arrows::spot;
use crate::theme::GROUND;

/// How round a button is.
const ROUND: f32 = 12.0;

/// In whole points, for the window manager.
pub(crate) fn area(place: Rect) -> Area {
    let (min, size) = (place.min, place.size());
    Area::new(min.x.round() as i32, min.y.round() as i32, size.x.round() as i32, size.y.round() as i32)
}

/// A panel that floats: its ground, and the shadow around it.
pub fn panel(ui: &mut Ui, place: Rect, corners: f32) {
    let ground = ui.ctx.theme.color(&GROUND);
    panel_of(ui, place, corners, ground);
}

/// The same on the wallpaper itself, in the same layer. Nothing is blurred there, so nothing shines through. Without a
/// `ground` of its own it is made of the same as the panels.
pub fn card(ui: &mut Ui, place: Rect, corners: f32, ground: Option<Color>) {
    let ground = ground.unwrap_or_else(|| ui.ctx.theme.color(&GROUND).alpha(1.0));
    panel_of(ui, place, corners, ground);
}

pub(crate) fn panel_of(ui: &mut Ui, place: Rect, corners: f32, ground: Color) {
    const SHADOW: Color = Color::rgba(0.0, 0.0, 0.0, 0.22);
    let dark = ui.ctx.theme.dark;
    // The ground lets the light through, so the shadow must not lie below it.
    let around = Mask::outside(Outline::new(place, corners));
    ui.masked(around, |ui| ui.painter().shadow(place.translate(vec2(0.0, 1.5)), corners, 4.0, SHADOW));
    ui.painter().fill(place, corners, ground);
    // On a dark wallpaper a dark panel has no edge of its own.
    if dark {
        ui.painter().stroke(place, corners, 1.0, Color::WHITE.fade(0.12));
    }
}

/// A panel with a line around it that can be seen on everything.
pub fn edged(ui: &mut Ui, place: Rect, corners: f32) {
    panel(ui, place, corners);
    let line = edge(ui);
    ui.painter().stroke(place, Corners::Round(corners), 1.5, line);
}

/// The line around what nobody has chosen.
pub fn edge(ui: &Ui) -> Color {
    if ui.ctx.theme.dark { Color::WHITE.fade(0.4) } else { ui.ctx.theme.accent.fade(0.6) }
}

/// Marks the one among others that Enter means.
pub fn mark(ui: &mut Ui, place: Rect) {
    let accent = ui.ctx.theme.accent;
    let tint = accent.fade(if ui.ctx.theme.dark { 0.3 } else { 0.16 });
    ui.painter().fill(place, Corners::Round(ROUND), tint);
    ui.painter().stroke(place.shrink(1.0), Corners::Round(ROUND - 1.0), 2.0, accent);
}

/// Of a card that lies in a window or in a panel. White buttons and thumbs can be seen on it.
pub fn ground(ui: &mut Ui, place: Rect) {
    let (color, line) = if ui.ctx.theme.dark {
        (Color::WHITE.fade(0.06), Color::WHITE.fade(0.05))
    } else {
        (Color::hex(0x2A_1E_5C).fade(0.065), Color::hex(0x2A_1E_5C).fade(0.045))
    };
    ui.painter().fill(place, ROUND, color);
    ui.painter().stroke(place, ROUND, 1.0, line);
}

/// A thin line around something white that lies on the window itself.
pub fn around(ui: &mut Ui, place: Rect) {
    if !ui.ctx.theme.dark {
        ui.painter().fill(place.expand(1.0), Corners::Capsule, Color::hex(0x2A_1E_5C).fade(0.13));
    }
}

/// A place that can be clicked. It shows when the pointer is over it, and stays lit while it is `on`.
pub fn button(ui: &mut Ui, name: impl std::hash::Hash, place: Rect, on: bool) -> Response {
    let id = ui.name(name);
    let mut response = ui.interact(id, place, Sense::Click);
    if response.focused {
        response.clicked |= ui.ctx.input.take_key(Key::Enter) || ui.ctx.input.take_key(Key::Space);
    }
    if response.hovered {
        ui.ctx.set_cursor(Cursor::Hand);
    }
    let light = match (on || response.held, response.hovered) {
        (true, _) => 1.0,
        (false, true) => 0.7,
        (false, false) => 0.0,
    };
    let light = ui.ctx.animate(id.with("light"), light, Motion::SMOOTH);
    let color = ui.surface.fill().fade(light);
    ui.painter().fill(place, Corners::Round(ROUND), color);
    ui.focusable(&response);
    // What lies below a question cannot be reached, and so not with the arrows either.
    if ui.is_enabled() {
        spot(ui, &response, false);
    }
    ui.focus_ring(id, place, ROUND);
    response
}
