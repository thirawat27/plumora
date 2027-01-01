//! Whether a program may have a picture of the screen. Without a yes it gets nothing.

use std::time::{Duration, Instant};

use alovira::input::Key;
use alovira::text::TextAlign;
use alovira::{Button, Color, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_look::surface::{Layer, Look, ScreenId};
use plumora_look::{Desktop, Program, around, layout, panel};

use crate::shot::{called, cover};

const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.45);
/// A click that was meant for what lay below does not allow anything.
const READS: Duration = Duration::from_millis(600);
const WIDE: f32 = 400.0;
const PAD: f32 = 24.0;
const SIGN: f32 = 40.0;
const HIGH: f32 = 36.0;
const TITLE: TextStyle = TextStyle::new(17.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(3);
const TEXT: TextStyle = TextStyle::new(14.0).align(TextAlign::Center).max_lines(6);

pub struct Question {
    who: String,
    screen: ScreenId,
    is_allowed: Option<bool>,
    /// When it was first seen.
    since: Option<Instant>,
}

impl Question {
    pub fn new(who: String, screen: ScreenId) -> Self {
        Self { who, screen, is_allowed: None, since: None }
    }

    pub fn is_allowed(&self) -> bool {
        self.is_allowed == Some(true)
    }
}

impl Program for Question {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        desktop.screens.iter().map(|screen| cover(screen.id, screen.id == self.screen)).collect()
    }

    fn is_done(&self) -> bool {
        self.is_allowed.is_some()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        ui.painter().fill(all, 0.0, DIM);
        if layer.screen != self.screen {
            return Look::default();
        }
        if ui.ctx.input.take_key(Key::Escape) {
            self.is_allowed = Some(false);
        }
        let is_read = self.since.get_or_insert_with(Instant::now).elapsed() >= READS;
        let words = &desktop.words;
        let known = called(desktop, &self.who);
        let wide = WIDE.min(all.width() - 16.0);
        let inner = wide - 2.0 * PAD;
        let title = words.fill("{program} wants a picture of the screen", &[("program", known)]);
        let title = layout(ui, &title, &TITLE, Some(inner));
        let text = words.say("It sees everything that is on it now. It gets only this one picture.");
        let text = layout(ui, text, &TEXT, Some(inner));
        let high = (2.0 * PAD + SIGN + title.size.y + text.size.y + HIGH + 38.0).ceil();
        let (left, top) = (all.center().x - 0.5 * wide, all.center().y - 0.5 * high);
        let place = rect(left.round(), top.round(), wide, high);
        panel(ui, place, 16.0);
        let (ink, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let mut y = place.min.y + PAD;
        ui.painter().icon(vec2(place.center().x, y + 0.5 * SIGN), SIGN, icons::CAMERA, accent);
        y += SIGN + 10.0;
        ui.painter().text(vec2(place.min.x + PAD, y), &title, ink);
        y += title.size.y + 8.0;
        ui.painter().text(vec2(place.min.x + PAD, y), &text, ink);
        let y = place.max.y - PAD - HIGH;
        let half = 0.5 * (inner - 10.0);
        let mut parts = [place.min.x + PAD, place.max.x - PAD - half];
        if words.is_from_right() {
            parts.reverse();
        }
        for (x, name, is_yes) in [(parts[0], words.say("Cancel"), false), (parts[1], words.say("Allow"), true)] {
            let id = ui.name(("answer", is_yes));
            let answer = Button::new(name).width(half);
            let answer = if is_yes { answer.prominent() } else { answer };
            if !is_yes {
                around(ui, rect(x, y, half, HIGH));
            }
            if ui.at(id, rect(x, y, half, HIGH), |ui| ui.add(answer)).inner.clicked && (!is_yes || is_read) {
                self.is_allowed = Some(is_yes);
            }
        }
        Look::default()
    }
}
