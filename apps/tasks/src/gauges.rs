//! How busy the whole computer is, with the last two minutes.

use std::collections::VecDeque;

use alovira::access::{AccessNode, Role};
use alovira::{Color, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_busy::{Whole, percent};
use plumora_files::shown;
use plumora_look::words::to_say;
use plumora_look::{Desktop, ground, layout};

/// Of looks.
const LONG: usize = 60;
const NAMES: [&str; 4] = [to_say("Processor"), to_say("Memory"), to_say("Disk"), to_say("Network")];
const COLORS: [u32; 4] = [0x6B_4F_D3, 0x2F_8F_E8, 0x1F_A9_71, 0xE0_7B_2E];
pub const HIGH: f32 = 96.0;
const BETWEEN: f32 = 10.0;
const PADDING: f32 = 12.0;

#[derive(Default)]
pub struct Gauges {
    now: Whole,
    before: [VecDeque<f32>; 4],
}

impl Gauges {
    pub fn add(&mut self, now: &Whole) {
        let part = |(used, all): (u64, u64)| if all == 0 { 0.0 } else { used as f32 / all as f32 };
        let sum = |(one, other): (u64, u64)| (one + other) as f32;
        let values = [now.processor, part(now.memory), sum(now.disk), sum(now.network)];
        for (kept, value) in self.before.iter_mut().zip(values) {
            if kept.is_empty() {
                kept.extend([0.0; LONG]);
            }
            kept.pop_front();
            kept.push_back(value);
        }
        self.now = now.clone();
    }

    pub fn show(&self, ui: &mut Ui, place: Rect, desktop: &Desktop) {
        let words = &desktop.words;
        let Whole { processor, memory, disk, network, .. } = &self.now;
        let both = |(one, other): (u64, u64), text| words.fill(text, &[("in", &shown(one)), ("out", &shown(other))]);
        let of = words.fill("{used} of {all}", &[("used", &shown(memory.0)), ("all", &shown(memory.1))]);
        let texts = [percent(*processor), of, both(*disk, "{in}/s · {out}/s"), both(*network, "{in}/s · {out}/s")];
        let wide = (place.width() - 3.0 * BETWEEN) / 4.0;
        for (number, text) in texts.iter().enumerate() {
            let from = if words.is_from_right() { 3 - number } else { number } as f32 * (wide + BETWEEN);
            let tile = rect(place.min.x + from, place.min.y, wide, HIGH);
            self.tile(ui, tile, number, text, desktop);
        }
    }

    fn tile(&self, ui: &mut Ui, place: Rect, number: usize, text: &str, desktop: &Desktop) {
        ground(ui, place);
        let id = ui.name(("gauge", number));
        let name = desktop.words.say(NAMES[number]);
        let room = place.width() - 2.0 * PADDING;
        let lines = [
            (layout(ui, name, &TextStyle::new(12.5).max_lines(1), Some(room)), ui.surface.secondary()),
            (
                layout(ui, text, &TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1), Some(room)),
                ui.surface.text(),
            ),
        ];
        let mut top = place.min.y + 9.0;
        for (line, ink) in &lines {
            let left =
                if desktop.words.is_from_right() { place.max.x - PADDING - line.size.x } else { place.min.x + PADDING };
            ui.painter().text(vec2(left, top), line, *ink);
            top += line.size.y;
        }
        let kept: Vec<f32> = self.before[number].iter().copied().collect();
        let area =
            Rect::from_min_max(vec2(place.min.x + PADDING, top + 4.0), vec2(place.max.x - PADDING, place.max.y - 9.0));
        if kept.is_empty() || area.height() < 8.0 {
            return;
        }
        // A part of a whole is as high as it is, and the others are as high as their highest.
        let most = if number < 2 { 1.0 } else { kept.iter().fold(200_000.0_f32, |one, other| one.max(*other)) };
        let step = area.width() / kept.len() as f32;
        let color = Color::hex(COLORS[number]);
        for (place, value) in kept.iter().enumerate() {
            let high = (value / most * area.height()).max(1.0);
            let bar = rect(area.min.x + place as f32 * step, area.max.y - high, step - 1.0, high);
            ui.painter().fill(bar, 1.0, color.fade(if high > 1.0 { 0.85 } else { 0.35 }));
        }
        ui.describe(|| AccessNode::new(id, Role::Label, place, format!("{name}: {text}")));
    }
}
