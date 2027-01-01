//! A slider with lines and numbers below it, so that everybody sees where it stands and where it can go.

use std::ops::RangeInclusive;

use alovira::{Sense, Slider, TextStyle, Ui, rect, vec2};

use crate::text::layout_line;

/// Of the slider, and all of it with the numbers.
const TRACK: f32 = 28.0;
pub const RULED_HIGH: f32 = 48.0;
/// The button of the slider stays so far away from both ends.
const INSET: f32 = 18.5;
const NUMBER: TextStyle = TextStyle::new(11.0).max_lines(1);

/// Round numbers from the least to the most, and not so many that nobody can read them.
fn marks(least: i64, most: i64) -> Vec<i64> {
    let span = most - least;
    let tens = (0..).map(|power| 10_i64.saturating_pow(power));
    let mut steps = tens.flat_map(|ten| [10, 15, 20, 25, 30, 50, 60, 90].map(|part| part * ten));
    // The steps are in tenths: there is none of one and a half.
    let step = steps.find(|step| step % 10 == 0 && step * 4 >= span * 10).map_or(1, |step| step / 10);
    let first = least.div_euclid(step) + 1;
    let inside = (first..).map(|number| number * step).take_while(|mark| *mark < most);
    // Nothing lies close to an end.
    let inside = inside.filter(|mark| (mark - least) * 12 >= span && (most - mark) * 12 >= span);
    [least].into_iter().chain(inside).chain((most > least).then_some(most)).collect()
}

/// A click on a number goes there. `unit` stands after each of them. Says whether it is another number now.
pub fn ruled(ui: &mut Ui, name: &str, now: &mut i64, (range, unit): (RangeInclusive<i64>, &str), wide: f32) -> bool {
    let before = *now;
    let place = ui.allocate(vec2(wide, RULED_HIGH));
    let (least, most) = (*range.start(), *range.end());
    let long = (wide - 2.0 * INSET) / (most - least).max(1) as f32;
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    let mut end = f32::MIN;
    for mark in marks(least, most) {
        let middle = place.min.x + INSET + (mark - least) as f32 * long;
        let is_here = mark == *now;
        let text = layout_line(ui, &format!("{mark}{unit}"), &NUMBER, 60.0);
        let left = (middle - 0.5 * text.size.x).round();
        let line = rect(middle.round() - 0.5, place.min.y + TRACK - 3.0, 1.0, 5.0);
        ui.painter().fill(line, 0.0, if is_here { ink } else { quiet.fade(0.7) });
        // Two of them would lie on each other.
        if left < end + 5.0 {
            continue;
        }
        end = left + text.size.x;
        let top = place.min.y + TRACK + 3.0;
        let id = ui.name(("mark", name, mark));
        let response = ui.interact(id, rect(left - 3.0, top, text.size.x + 6.0, place.max.y - top), Sense::Click);
        let ink = if is_here || response.hovered { ink } else { quiet };
        ui.painter().text(vec2(left, top), &text, ink);
        if response.clicked {
            *now = mark;
        }
    }
    let id = ui.name(("ruled", name));
    ui.at(id, rect(place.min.x, place.min.y - 1.0, wide, TRACK), |ui| {
        ui.add(Slider::new(name, now, range).width(wide).scale(0.85));
    });
    *now != before
}

#[cfg(test)]
mod tests {
    use super::marks;

    #[test]
    fn the_numbers_are_round_and_few() {
        assert_eq!(marks(5, 120), [5, 30, 60, 90, 120]);
        assert_eq!(marks(1, 100), [1, 25, 50, 75, 100]);
        assert_eq!(marks(0, 23), [0, 6, 12, 18, 23]);
        assert_eq!(marks(-180, 180), [-180, -90, 0, 90, 180]);
        assert_eq!(marks(1500, 6000), [1500, 3000, 4500, 6000]);
        assert_eq!(marks(1, 4), [1, 2, 3, 4]);
        assert_eq!(marks(7, 7), [7]);
    }
}
