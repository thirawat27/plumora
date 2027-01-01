//! Choosing one of several.

use alovira::access::{AccessNode, Role};
use alovira::{Color, ComboBox, Motion, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_words::Words;

use crate::parts::button;
use crate::text::layout;

const COMBO: f32 = 200.0;
const CORNERS: f32 = 12.0;

/// A few short ones lie beside each other. Says whether another one was chosen.
pub fn one_of(ui: &mut Ui, words: &Words, name: &str, place: &mut usize, names: &[&str]) -> bool {
    const MOST: usize = 4;
    const HIGH: f32 = 32.0;
    const PADDING: f32 = 14.0;
    const GAP: f32 = 2.0;
    /// Around all of them, which are one thing.
    const AROUND: f32 = 3.0;
    let is_mirrored = words.is_from_right();
    let names: Vec<String> = names.iter().map(|name| words.say(name).to_string()).collect();
    let style = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);
    let texts: Vec<_> = names.iter().map(|name| layout(ui, name, &style, None)).collect();
    let wide = |text: &Vec2| text.x.ceil() + 2.0 * PADDING;
    let all = texts.iter().map(|text| wide(&text.size) + GAP).sum::<f32>() - GAP;
    if names.len() > MOST || all > 0.85 * ui.available_width() {
        return one_of_said(ui, name, place, &names);
    }
    let track = ui.allocate(vec2(all + 2.0 * AROUND, HIGH + 2.0 * AROUND));
    let ground = ui.surface.fill().fade(0.75);
    ui.painter().fill(track, CORNERS, ground);
    let whole = track.shrink(AROUND);
    let mut left = if is_mirrored { whole.max.x } else { whole.min.x };
    let before = *place;
    for (number, text) in texts.iter().enumerate() {
        let wide = wide(&text.size);
        left -= if is_mirrored { wide } else { 0.0 };
        let area = rect(left, whole.min.y, wide, HIGH);
        left += if is_mirrored { -GAP } else { wide + GAP };
        let is_chosen = number == before;
        let response = button(ui, (name, number), area, false);
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(is_chosen)), Motion::SMOOTH);
        let accent = ui.ctx.theme.accent.fade(part);
        ui.painter().fill(area, CORNERS - 2.0, accent);
        let ink = ui.surface.text().lerp(Color::WHITE, part);
        ui.painter().text(area.center() - text.size * 0.5, text, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Radio, area, names[number].as_str()).toggled(is_chosen));
        if response.clicked {
            *place = number;
        }
    }
    *place != before
}

pub fn one_of_said(ui: &mut Ui, name: &str, place: &mut usize, names: &[String]) -> bool {
    if *place < names.len() {
        return ComboBox::new(name, place, names).width(COMBO).show(ui).changed;
    }
    // Nothing is chosen yet, and an empty field would look broken.
    let all: Vec<&str> = ["—"].into_iter().chain(names.iter().map(String::as_str)).collect();
    let mut chosen = 0;
    let is_new = ComboBox::new(name, &mut chosen, &all).width(COMBO).show(ui).changed && chosen > 0;
    if is_new {
        *place = chosen - 1;
    }
    is_new
}
