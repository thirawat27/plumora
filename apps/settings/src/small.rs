//! A small picture of the desktop, as it is set.

use alovira::{Color, Corners, Rect, Ui, rect, vec2};
use plumora_look::settings::{Bar, Edge, WALLPAPER};
use plumora_look::{Picture, picture, show_cover};

use crate::here::Here;

const LIGHT: Picture = picture!("wallpaper", "plumora-light");
const DARK: Picture = picture!("wallpaper", "plumora-dark");
/// Of the icons on the bar.
const ICONS: [u32; 5] = [0xFF_C0_3D, 0xFF_8A_3C, 0x3F_7D_EC, 0x44_9C_F2, 0xE5_48_4D];
const CORNERS: f32 = 8.0;

/// Fills the place. The size of a bar is shown as it is beside a screen that is 1080 points high.
pub fn desktop(ui: &mut Ui, here: &Here, place: Rect, dark: bool, bars: &[Bar]) {
    let wallpaper = here.desktop.settings.get(&WALLPAPER);
    match wallpaper.strip_prefix('#').and_then(|color| u32::from_str_radix(color, 16).ok()) {
        Some(color) => ui.painter().fill(place, CORNERS, Color::hex(color)),
        None => show_cover(ui, place, CORNERS, if dark { DARK } else { LIGHT }),
    }
    let high = 0.56 * place.height();
    let size = vec2((1.52 * high).min(0.6 * place.width()), high);
    let middle = vec2(place.center().x, place.min.y + 0.43 * place.height());
    window(ui, Rect::from_center_size(middle, size), dark);
    for bar in bars {
        draw_bar(ui, place, bar, dark);
    }
}

fn window(ui: &mut Ui, place: Rect, dark: bool) {
    let [ground, side, strong, quiet] = if dark {
        [0x3A_3B_45, 0x2C_2D_35, 0xF2_F2_F6, 0x7C_7E_8C]
    } else {
        [0xFF_FF_FF, 0xEE_ED_F3, 0x25_25_2C, 0xC9_C7_D6]
    }
    .map(Color::hex);
    let accent = ui.ctx.theme.accent;
    let (w, h) = (place.width(), place.height());
    let at = |x: f32, y: f32, wide: f32, high: f32| rect(place.min.x + x * w, place.min.y + y * h, wide * w, high * h);
    let mut painter = ui.painter();
    painter.shadow(place.translate(vec2(0.0, 2.0)), 6.0, 6.0, Color::BLACK.fade(0.28));
    painter.fill(place, 6.0, ground);
    painter.fill(at(0.0, 0.0, 0.31, 1.0), Corners::Round(6.0), side);
    for number in 0..4 {
        let color = if number == 0 { accent } else { quiet };
        painter.fill(at(0.05, 0.16 + 0.12 * number as f32, 0.2, 0.045), Corners::Capsule, color);
    }
    painter.fill(at(0.37, 0.15, 0.28, 0.07), Corners::Capsule, strong);
    painter.fill(at(0.37, 0.29, 0.55, 0.035), Corners::Capsule, quiet);
    painter.fill(at(0.37, 0.38, 0.43, 0.035), Corners::Capsule, quiet);
    painter.fill(at(0.37, 0.82, 0.12, 0.085), Corners::Capsule, accent);
    painter.fill(at(0.74, 0.80, 0.2, 0.12), Corners::Round(4.0), accent);
}

fn draw_bar(ui: &mut Ui, screen: Rect, bar: &Bar, dark: bool) {
    let away = 0.018 * screen.height();
    let thick = (bar.size as f32 / 1080.0 * 2.0 * screen.height()).max(6.0);
    let inner = screen.shrink(away);
    let lies = matches!(bar.edge, Edge::Bottom | Edge::Top);
    let place = match bar.edge {
        Edge::Bottom => Rect::from_min_max(vec2(inner.min.x, inner.max.y - thick), inner.max),
        Edge::Top => Rect::from_min_max(inner.min, vec2(inner.max.x, inner.min.y + thick)),
        Edge::Left => Rect::from_min_max(inner.min, vec2(inner.min.x + thick, inner.max.y)),
        Edge::Right => Rect::from_min_max(vec2(inner.max.x - thick, inner.min.y), inner.max),
    };
    let (ground, ink) = if dark { (0x42_43_4E, 0xF2_F2_F6) } else { (0xFB_FB_FC, 0x25_25_2C) };
    let accent = ui.ctx.theme.accent;
    let mut painter = ui.painter();
    painter.fill(place, Corners::Round(0.3 * thick), Color::hex(ground).fade(0.92));
    let (icon, step) = (0.58 * thick, 0.95 * thick);
    // How far along the bar, from its beginning.
    let spot = |along: f32| {
        if lies { vec2(place.min.x + along, place.center().y) } else { vec2(place.center().x, place.min.y + along) }
    };
    painter.fill(Rect::from_center_size(spot(0.6 * thick), vec2(icon, icon)), Corners::Capsule, accent);
    for (number, color) in ICONS.into_iter().enumerate() {
        let middle = spot(0.6 * thick + step * (number as f32 + 1.25));
        painter.fill(Rect::from_center_size(middle, vec2(icon, icon)), 0.28 * icon, Color::hex(color));
    }
    let long = if lies { place.width() } else { place.height() };
    let (wide, high) = if lies { (1.3 * thick, 0.16 * thick) } else { (0.62 * thick, 0.13 * thick) };
    let clock = spot(long - if lies { 0.95 * thick } else { 0.7 * thick });
    let line = |down: f32, part: f32| Rect::from_center_size(clock + vec2(0.0, down * thick), vec2(part * wide, high));
    painter.fill(line(-0.14, 1.0), Corners::Capsule, Color::hex(ink));
    painter.fill(line(0.16, 0.7), Corners::Capsule, Color::hex(ink).fade(0.45));
}
