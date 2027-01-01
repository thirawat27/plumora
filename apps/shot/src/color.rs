//! Finds the color of a point, with everything around the pointer made larger.

use std::os::fd::BorrowedFd;

use alovira::input::Key;
use alovira::{Color, Corners, Cursor, Mask, Outline, Rect, Sense, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_base::{Bell, Heard};
use plumora_look::surface::{Layer, Look};
use plumora_look::{Desktop, Program, layout, panel};

use crate::draw::color;
use crate::frame;
use crate::shot::{Shot, called, cover};

/// So many pixels lie beside the one in the middle.
const BESIDE: i32 = 7;
/// How large one is shown, in points.
const ONE: f32 = 10.0;
const ROUND: f32 = (2 * BESIDE + 1) as f32 * ONE;
const WORD: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1);

pub struct Pick {
    shots: Vec<Shot>,
    used: usize,
    who: Option<String>,
    /// The pixel on the screen that is used.
    at: Option<(i32, i32)>,
    end: Option<Option<[u8; 3]>>,
    bell: Option<(Bell<()>, Heard<()>)>,
}

/// As everybody writes it, such as `#6A57D5`.
pub fn said([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

impl Pick {
    pub fn new(shots: Vec<Shot>, used: usize, who: Option<String>) -> Self {
        let bell = if shots.len() > 1 { plumora_base::bell().ok() } else { None };
        Self { shots, used, who, at: None, end: None, bell }
    }

    /// Nothing if somebody has left it.
    pub fn done(&self) -> Option<[u8; 3]> {
        self.end.flatten()
    }

    fn show(&mut self, number: usize, ui: &mut Ui, desktop: &Desktop) {
        let all = ui.area();
        let shot = &mut self.shots[number];
        frame::image(ui, shot, all, all);
        let size = (shot.picture.size.0.cast_signed(), shot.picture.size.1.cast_signed());
        let scale = size.0 as f32 / all.width().max(1.0);
        let id = ui.name("screen");
        let response = ui.interact(id, all, Sense::Click);
        ui.ctx.set_cursor(Cursor::Crosshair);
        let moved = ui.ctx.input.pointer_delta != Vec2::ZERO || response.pressed || self.at.is_none();
        if let Some(pointer) = response.pointer.filter(|_| response.hovered && moved) {
            let pixel = (pointer - all.min) * scale;
            let new = Some(((pixel.x as i32).clamp(0, size.0 - 1), (pixel.y as i32).clamp(0, size.1 - 1)));
            if self.used != number
                && let Some((bell, _)) = &self.bell
            {
                bell.send(());
            }
            (self.at, self.used) = (new, number);
        }
        if self.used != number {
            return;
        }
        let mut at = self.at.unwrap_or((size.0 / 2, size.1 / 2));
        let step = if ui.ctx.input.modifiers.ctrl { 10 } else { 1 };
        for (key, x, y) in [(Key::Left, -1, 0), (Key::Right, 1, 0), (Key::Up, 0, -1), (Key::Down, 0, 1)] {
            while ui.ctx.input.take_key(key) {
                at = ((at.0 + x * step).clamp(0, size.0 - 1), (at.1 + y * step).clamp(0, size.1 - 1));
                self.at = Some(at);
            }
        }
        let here = self.shots[number].picture.color(at.0, at.1);
        self.show_glass(ui, number, at, all, scale);
        if response.clicked || ui.ctx.input.take_key(Key::Enter) {
            self.end = Some(Some(here));
        } else if response.secondary_clicked || ui.ctx.input.take_key(Key::Escape) {
            self.end = Some(None);
        }
        let words = &desktop.words;
        let says = match &self.who {
            Some(who) => {
                let known = called(desktop, who);
                words.fill("{program} wants a color from the screen", &[("program", known)])
            }
            None => words.say("Click the color that you want").to_string(),
        };
        // It gives way to the pointer.
        if at.1 as f32 / scale > 140.0 {
            frame::say(ui, all, &says);
        }
    }

    fn show_glass(&self, ui: &mut Ui, number: usize, at: (i32, i32), all: Rect, scale: f32) {
        let picture = &self.shots[number].picture;
        let point = all.min + vec2(at.0 as f32 + 0.5, at.1 as f32 + 0.5) * (1.0 / scale);
        // Beside the pointer, on the side with more room.
        let away = 0.5 * ROUND + 26.0;
        let side = |at: f32, end: f32| if at + away + 0.5 * ROUND + 40.0 < end { at + away } else { at - away };
        let middle = vec2(side(point.x, all.max.x), side(point.y, all.max.y)).max(Vec2::splat(0.5 * ROUND));
        let glass = Rect::from_center_size(middle, Vec2::splat(ROUND));
        panel(ui, glass.expand(4.0), 0.5 * ROUND + 4.0);
        ui.masked(Mask::inside(Outline::new(glass, Corners::Capsule)), |ui| {
            for y in -BESIDE..=BESIDE {
                for x in -BESIDE..=BESIDE {
                    let (px, py) = (at.0 + x, at.1 + y);
                    let is_there = px >= 0 && py >= 0 && px < picture.all().width && py < picture.all().height;
                    let is = if is_there { color(picture.color(px, py)) } else { Color::BLACK };
                    let start = glass.min + vec2((x + BESIDE) as f32, (y + BESIDE) as f32) * ONE;
                    ui.painter().fill(rect(start.x, start.y, ONE, ONE), Corners::Sharp, is);
                }
            }
        });
        let one = Rect::from_center_size(glass.center(), Vec2::splat(ONE));
        ui.painter().stroke(one.expand(2.5), 2.0, 2.5, Color::BLACK.fade(0.6));
        ui.painter().stroke(one.expand(1.5), 2.0, 1.5, Color::WHITE);
        let here = picture.color(at.0, at.1);
        let text = layout(ui, &format!("\u{2066}{}\u{2069}", said(here)), &WORD, None);
        let size = text.size + vec2(48.0, 14.0);
        let below = glass.max.y + 10.0;
        let top = if below + size.y < all.max.y { below } else { glass.min.y - 10.0 - size.y };
        let place = rect((middle.x - 0.5 * size.x).round(), top.round(), size.x, size.y);
        panel(ui, place, 0.5 * size.y);
        let dot = Rect::from_center_size(vec2(place.min.x + 20.0, place.center().y), Vec2::splat(16.0));
        ui.painter().fill(dot, Corners::Capsule, color(here));
        let ink = ui.surface.text();
        ui.painter().stroke(dot, Corners::Capsule, 1.0, ink.fade(0.25));
        ui.painter().text(place.min + vec2(35.0, 7.0), &text, ink);
    }
}

impl Program for Pick {
    fn layers(&self, _: &Desktop) -> Vec<Layer> {
        let layer = |(number, shot): (usize, &Shot)| cover(shot.screen, number == self.used);
        self.shots.iter().enumerate().map(layer).collect()
    }

    fn is_done(&self) -> bool {
        self.end.is_some()
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.bell.as_ref().map(|(_, heard)| heard.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.bell.as_mut().is_some_and(|(_, heard)| !heard.take().is_empty())
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if let Some(number) = self.shots.iter().position(|shot| shot.screen == layer.screen) {
            self.show(number, ui, desktop);
        }
        Look::default()
    }
}

#[cfg(test)]
mod tests {
    use super::said;

    #[test]
    fn a_color_is_written_as_everywhere() {
        assert_eq!(said([106, 87, 213]), "#6A57D5");
        assert_eq!(said([0, 1, 255]), "#0001FF");
    }
}
