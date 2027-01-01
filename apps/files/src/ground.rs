//! What all dialogs are made of: the panel, its texts and its buttons.

use alovira::input::Key;
use alovira::{Color, Rect, Sense, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{layout, panel, told_heading, told_text};

use crate::lay::Lay;
use crate::small::{wide_of, word, write};

pub const PAD: f32 = 20.0;
pub const TITLE: f32 = 54.0;
pub const LOW: f32 = 64.0;
pub const BUTTON: f32 = 36.0;

/// The panel with its title, in the middle and never larger than the window. What is in it has this room.
pub fn frame(ui: &mut Ui, whole: Lay, (wide, high): (f32, f32), title: &str) -> Lay {
    // Nothing below it hears a click.
    let id = ui.name("below");
    ui.interact(id, whole.area, Sense::Drag);
    ui.painter().fill(whole.area, 16.0, Color::BLACK.fade(0.28));
    let size = vec2(wide.min(whole.wide() - 24.0), high.min(whole.area.height() - 24.0));
    let place = Rect::from_center_size(whole.area.center(), size);
    let place = rect(place.min.x.round(), place.min.y.round(), size.x, size.y);
    panel(ui, place, 18.0);
    // The panel lets light through, and the files below it would disturb.
    let ground = ui.ctx.theme.color(&plumora_look::GROUND);
    ui.painter().fill(place, 18.0, ground);
    let own = whole.with(place);
    let inner = own.with(own.part(PAD, own.wide() - PAD));
    let head = inner.top(TITLE);
    let ink = ui.surface.text();
    write(ui, head, (0.0, head.wide()), title, &TextStyle::new(17.0).weight(Weight::Bold), ink);
    told_heading(ui, "dialog title", head.area, title);
    inner.below(TITLE)
}

/// Some lines of text at the top. Says how high they are.
pub fn say(ui: &mut Ui, lay: Lay, text: &str) -> f32 {
    let line = layout(ui, text, &TextStyle::new(14.0), Some(lay.wide()));
    let ink = ui.surface.text();
    ui.painter().text(lay.area.min, &line, ink);
    told_text(ui, ("said", text), rect(lay.area.min.x, lay.area.min.y, lay.wide(), line.size.y), text);
    line.size.y
}

/// The buttons at the bottom. The last one is the main one, and can be out of use.
pub fn choices(ui: &mut Ui, lay: Lay, names: &[&str], can: bool) -> Option<usize> {
    let row = lay.area.max.y - LOW + 0.5 * (LOW - BUTTON);
    let row = lay.with(rect(lay.area.min.x, row, lay.wide(), BUTTON));
    let wides: Vec<f32> = names.iter().map(|name| wide_of(ui, name)).collect();
    let gaps = 8.0 * (names.len() - 1) as f32;
    let shrink = ((lay.wide() - gaps) / wides.iter().sum::<f32>()).min(1.0);
    let (mut from, mut clicked) = (0.0, None);
    for (at, name) in names.iter().enumerate().rev() {
        let wide = wides[at] * shrink;
        let is_main = at + 1 == names.len();
        let place = row.at_end(from, from + wide);
        if ui.enabled(can || !is_main, |ui| word(ui, place, name, is_main)) {
            clicked = Some(at);
        }
        from += wide + 8.0;
    }
    clicked
}

/// Without a button that has the focus these belong to the whole dialog.
pub fn keys(ui: &mut Ui) -> (bool, bool) {
    let escape = ui.ctx.input.take_key(Key::Escape);
    (ui.ctx.focus().is_none() && ui.ctx.input.take_key(Key::Enter), escape)
}

/// A title, a text and some answers. The first one is what Escape means, and the last one is the main one.
pub fn question(ui: &mut Ui, whole: Lay, title: &str, text: &str, names: &[&str]) -> Option<usize> {
    let wide = 460.0_f32.min(whole.wide() - 24.0);
    let line = layout(ui, text, &TextStyle::new(14.0), Some(wide - 2.0 * PAD));
    let inner = frame(ui, whole, (wide, TITLE + line.size.y + 12.0 + LOW), title);
    say(ui, inner, text);
    let (enter, escape) = keys(ui);
    let clicked = choices(ui, inner, names, true);
    clicked.or(escape.then_some(0)).or(enter.then(|| names.len() - 1))
}

/// As [`question`], for something that cannot be undone: the main answer is red.
pub fn grave(ui: &mut Ui, whole: Lay, title: &str, text: &str, names: &[&str]) -> Option<usize> {
    let theme = &mut ui.ctx.theme;
    let accent = std::mem::replace(&mut theme.accent, theme.danger);
    let answer = question(ui, whole, title, text, names);
    ui.ctx.theme.accent = accent;
    answer
}

/// A line with a mark that can be turned on and off. Whether it was clicked.
pub fn check(ui: &mut Ui, row: Lay, text: &str, is_on: bool) -> bool {
    let response = plumora_look::button(ui, ("check", text), row.area, false);
    ui.describe(|| {
        alovira::access::AccessNode::new(response.id, alovira::access::Role::CheckBox, row.area, text).toggled(is_on)
    });
    let square = Rect::from_center_size(row.part(4.0, 24.0).center(), vec2(18.0, 18.0));
    let (ink, accent) = (ui.surface.text(), ui.ctx.theme.accent);
    if is_on {
        ui.painter().fill(square, 5.0, accent);
        ui.painter().icon(square.center(), 12.0, alovira::Icon::Check, alovira::Color::WHITE);
    } else {
        ui.painter().stroke(square, 5.0, 1.4, ink.fade(0.6));
    }
    write(ui, row, (34.0, row.wide() - 40.0), text, &TextStyle::new(14.0), ink);
    response.clicked
}
