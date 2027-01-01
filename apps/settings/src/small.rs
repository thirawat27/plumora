//! A small picture of the desktop, as it is set.

use alovira::{Color, Corners, Rect, Ui, Vec2, rect, vec2};
use plumora_look::settings::{Bar, Edge, Part, WALLPAPER};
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
        draw_bar(ui, here, place, bar, dark);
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

fn draw_bar(ui: &mut Ui, here: &Here, screen: Rect, bar: &Bar, dark: bool) {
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
    let ground = if dark { 0x42_43_4E } else { 0xFB_FB_FC };
    ui.painter().fill(place, Corners::Round(0.3 * thick), Color::hex(ground).fade(0.92));
    let long = if lies { place.width() } else { place.height() };
    let around = 0.12 * thick;
    for (number, parts) in bar.parts.iter().enumerate() {
        let all: f32 = parts.iter().map(|part| length(*part, lies) * thick).sum();
        let mut along = match number {
            0 => around,
            1 => 0.5 * (long - all),
            _ => long - around - all,
        };
        for part in parts {
            let takes = length(*part, lies) * thick;
            // How far along the bar the middle of it is, from the beginning.
            let middle = along + 0.5 * takes;
            let middle = match lies {
                true if here.is_mirrored => vec2(place.max.x - middle, place.center().y),
                true => vec2(place.min.x + middle, place.center().y),
                false => vec2(place.center().x, place.min.y + middle),
            };
            draw_part(ui, *part, middle, thick, lies, dark);
            along += takes;
        }
    }
}

/// How much of a bar it takes, for one that is as thick as 1.
fn length(part: Part, lies: bool) -> f32 {
    match part {
        Part::Start | Part::Overview => 0.95,
        Part::Programs => 0.95 * ICONS.len() as f32,
        Part::Workspaces => 1.8,
        Part::Clock if lies => 1.7,
        Part::Clock => 0.9,
        Part::Status => 1.0,
        // Nothing stands there at first.
        _ => 0.0,
    }
}

fn draw_part(ui: &mut Ui, part: Part, middle: Vec2, thick: f32, lies: bool, dark: bool) {
    let ink = Color::hex(if dark { 0xF2_F2_F6 } else { 0x25_25_2C });
    let accent = ui.ctx.theme.accent;
    let icon = 0.58 * thick;
    let next = |step: f32| middle + if lies { vec2(step * thick, 0.0) } else { vec2(0.0, step * thick) };
    let mut painter = ui.painter();
    let mut sign = |at: Vec2, size: f32, corners: Corners, color: Color| {
        painter.fill(Rect::from_center_size(at, vec2(size, size)), corners, color);
    };
    match part {
        Part::Start => sign(middle, icon, Corners::Capsule, accent),
        Part::Overview => sign(middle, 0.8 * icon, Corners::Round(0.2 * icon), ink.fade(0.35)),
        Part::Programs => {
            for (number, color) in ICONS.into_iter().enumerate() {
                let at = next(0.95 * (number as f32 - 0.5 * (ICONS.len() - 1) as f32));
                sign(at, icon, Corners::Round(0.28 * icon), Color::hex(color));
            }
        }
        Part::Workspaces => {
            sign(next(-0.5), 0.6 * icon, Corners::Capsule, accent);
            sign(middle, 0.5 * icon, Corners::Capsule, ink.fade(0.35));
            sign(next(0.5), 0.5 * icon, Corners::Capsule, ink.fade(0.35));
        }
        Part::Status => {
            sign(next(-0.22), 0.4 * icon, Corners::Capsule, ink.fade(0.6));
            sign(next(0.22), 0.4 * icon, Corners::Capsule, ink.fade(0.6));
        }
        Part::Clock => {
            let (wide, high) = if lies { (1.3 * thick, 0.16 * thick) } else { (0.62 * thick, 0.13 * thick) };
            for (down, much, color) in [(-0.14, 1.0, ink), (0.16, 0.7, ink.fade(0.45))] {
                let line = Rect::from_center_size(middle + vec2(0.0, down * thick), vec2(much * wide, high));
                painter.fill(line, Corners::Capsule, color);
            }
        }
        _ => {}
    }
}
