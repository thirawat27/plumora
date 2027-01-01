//! The row at the bottom of the overview: the sets of programs, and the button that makes one of the windows above it.

use alovira::input::Key;
use alovira::{Color, Corners, Icon, Rect, TextStyle, Ui, rect, vec2};
use plumora_look::words::{Words, to_say};
use plumora_look::{Field, button, layout, panel, told};

const NAME: TextStyle = TextStyle::new(13.5).max_lines(1);
pub const HIGH: f32 = 36.0;
const BETWEEN: f32 = 10.0;
/// Before and behind the text on a button.
const PAD: f32 = 16.0;
const CROSS: f32 = 24.0;
/// A name that is longer is cut.
const LONGEST: f32 = 220.0;
const FIELD: f32 = 300.0;
/// Of the name of a set.
const LETTERS: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Open(String),
    Forget(String),
    /// Somebody begins to write a name.
    Name,
    Keep(String),
    Stop,
}

pub fn new_field() -> Field {
    Field::new(None, LETTERS)
}

/// From the start as people read. What has no room any more is left out, and the search of the start menu finds it.
fn places(row: Rect, wide: &[f32], end: f32, is_mirrored: bool) -> Vec<Rect> {
    let mut count = wide.len();
    let long = |count: usize| wide[..count].iter().map(|wide| wide + BETWEEN).sum::<f32>() + end;
    while count > 0 && long(count) > row.width() {
        count -= 1;
    }
    let mut left = (row.center().x - long(count) / 2.0).round();
    let all = wide[..count].iter().copied().chain((end > 0.0).then_some(end));
    all.map(|wide| {
        let start = left;
        left += wide + BETWEEN;
        let start = if is_mirrored { row.min.x + row.max.x - start - wide } else { start };
        rect(start, row.min.y, wide, row.height())
    })
    .collect()
}

/// With a line around it, like the cards above.
fn edged(ui: &mut Ui, place: Rect) {
    panel(ui, place, HIGH / 2.0);
    let line = if ui.ctx.theme.dark { Color::WHITE.fade(0.4) } else { ui.ctx.theme.accent.fade(0.6) };
    ui.painter().stroke(place, Corners::Round(HIGH / 2.0), 1.5, line);
}

pub fn show(
    ui: &mut Ui,
    row: Rect,
    (sets, can_keep): (&[String], bool),
    naming: Option<&mut Field>,
    words: &Words,
) -> Option<Act> {
    let is_mirrored = words.is_from_right();
    let texts: Vec<_> = sets.iter().map(|name| layout(ui, name, &NAME, Some(LONGEST))).collect();
    let new = layout(ui, words.say(to_say("Keep these programs as a set")), &NAME, None);
    let wide: Vec<f32> = texts.iter().map(|text| (text.size.x + PAD + CROSS + 10.0).ceil()).collect();
    let end = match (&naming, can_keep) {
        (Some(_), _) => FIELD.min(row.width()),
        (None, true) => (new.size.x + 2.0 * PAD + 22.0).ceil().min(row.width()),
        (None, false) => 0.0,
    };
    let places = places(row, &wide, end, is_mirrored);
    let mut act = None;
    let count = places.len() - usize::from(end > 0.0);
    for ((name, text), place) in sets.iter().zip(&texts).zip(&places[..count]) {
        edged(ui, *place);
        let whole = button(ui, ("set", name), *place, false);
        told(ui, &whole, *place, name);
        let along = |from: f32, wide: f32| if is_mirrored { place.max.x - from - wide } else { place.min.x + from };
        let ink = ui.surface.text();
        let at = vec2(along(PAD, text.size.x).round(), (place.center().y - text.size.y / 2.0).round());
        ui.painter().text(at, text, ink);
        let left = along(place.width() - CROSS - 6.0, CROSS);
        let cross = rect(left, place.center().y - CROSS / 2.0, CROSS, CROSS);
        let is_on_cross = ui.ctx.input.pointer.is_some_and(|pointer| cross.contains(pointer));
        let forget = button(ui, ("forget", name), cross, false);
        told(ui, &forget, cross, words.say("Remove"));
        ui.painter().icon(cross.center(), 13.0, Icon::Close, ink);
        if forget.clicked {
            act = Some(Act::Forget(name.clone()));
        } else if whole.clicked && !is_on_cross {
            act = Some(Act::Open(name.clone()));
        }
    }
    let Some(place) = places.last().filter(|_| end > 0.0) else { return act };
    edged(ui, *place);
    if let Some(field) = naming {
        if ui.ctx.input.take_key(Key::Escape) {
            return Some(Act::Stop);
        }
        if ui.ctx.input.take_key(Key::Enter) {
            let name = field.text().trim().to_string();
            return Some(if name.is_empty() { Act::Stop } else { Act::Keep(name) });
        }
        field.show(ui, *place, words.say(to_say("Name of the set, then Enter")), is_mirrored);
        return act;
    }
    let keep = button(ui, "keep", *place, false);
    told(ui, &keep, *place, new.text());
    if keep.clicked {
        act = Some(Act::Name);
    }
    let ink = ui.surface.text();
    let along = |from: f32, wide: f32| if is_mirrored { place.max.x - from - wide } else { place.min.x + from };
    ui.painter().icon(vec2(along(PAD, 14.0) + 7.0, place.center().y), 14.0, Icon::Plus, ink);
    let at = vec2(along(PAD + 22.0, new.size.x).round(), (place.center().y - new.size.y / 2.0).round());
    ui.painter().text(at, &new, ink);
    let line = ui.surface.fill();
    ui.painter().stroke(*place, Corners::Capsule, 1.0, line);
    act
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::places;

    #[test]
    fn what_has_no_room_is_left_out() {
        let row = rect(20.0, 700.0, 500.0, 36.0);
        for is_mirrored in [false, true] {
            let all = places(row, &[150.0; 6], 200.0, is_mirrored);
            assert_eq!(all.len(), 2);
            assert!(all.iter().all(|place| place.min.x >= 20.0 && place.max.x <= 520.0), "{all:?}");
            assert_eq!(all[0].min.x < all[1].min.x, !is_mirrored);
        }
        assert_eq!(places(row, &[150.0], 0.0, false).len(), 1);
        assert_eq!(places(row, &[], 0.0, false).len(), 0);
    }
}
