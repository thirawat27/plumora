//! Places that are measured from the side at which lines begin, and the texts in them.

use alovira::{Color, Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_look::layout_line;

#[derive(Clone, Copy, Debug)]
pub struct Lay {
    pub area: Rect,
    pub is_mirrored: bool,
}

impl Lay {
    pub fn new(area: Rect, is_mirrored: bool) -> Self {
        Self { area, is_mirrored }
    }

    pub fn wide(self) -> f32 {
        self.area.width()
    }

    /// The same way of reading in another place.
    pub fn with(self, area: Rect) -> Self {
        Self { area, ..self }
    }

    /// From here to there, all of the height.
    pub fn part(self, from: f32, to: f32) -> Self {
        let (from, wide) = (from.min(to), (to - from).max(0.0));
        let left = if self.is_mirrored { self.area.max.x - from - wide } else { self.area.min.x + from };
        self.with(rect(left, self.area.min.y, wide, self.area.height()))
    }

    /// The same, measured from the other side.
    pub fn at_end(self, from: f32, to: f32) -> Self {
        self.part(self.wide() - to, self.wide() - from)
    }

    /// A part of this height that begins so far below the top.
    pub fn line(self, top: f32, high: f32) -> Self {
        self.with(rect(self.area.min.x, self.area.min.y + top, self.wide(), high))
    }

    pub fn without(self, beside: f32) -> Self {
        self.part(beside, self.wide() - beside)
    }

    /// Where a text of this size begins that stands at the start, in the middle of the height.
    pub fn text(self, size: Vec2) -> Vec2 {
        let left = if self.is_mirrored { self.area.max.x - size.x } else { self.area.min.x };
        vec2(left.round(), (self.area.center().y - 0.5 * size.y).round())
    }
}

/// A line of text at the start of a place, and shortened at its end. Says how wide it is.
pub fn write(ui: &mut Ui, lay: Lay, text: &str, style: &TextStyle, ink: Color) -> f32 {
    draw(ui, lay, text, (style, ink), false)
}

/// The same at the end of the place.
pub fn write_end(ui: &mut Ui, lay: Lay, text: &str, style: &TextStyle, ink: Color) -> f32 {
    draw(ui, lay, text, (style, ink), true)
}

fn draw(ui: &mut Ui, lay: Lay, text: &str, (style, ink): (&TextStyle, Color), is_at_end: bool) -> f32 {
    if lay.wide() < 6.0 || text.is_empty() {
        return 0.0;
    }
    let line = layout_line(ui, text, &style.max_lines(1), lay.wide());
    let place = Lay { is_mirrored: lay.is_mirrored != is_at_end, ..lay };
    ui.painter().text(place.text(line.size), &line, ink);
    line.size.x
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::Lay;

    #[test]
    fn a_mirrored_part_lies_at_the_other_side() {
        let area = rect(10.0, 5.0, 100.0, 40.0);
        let (one, other) = (Lay::new(area, false), Lay::new(area, true));
        assert_eq!((one.part(0.0, 20.0).area.min.x, other.part(0.0, 20.0).area.min.x), (10.0, 90.0));
        assert_eq!((one.at_end(5.0, 20.0).area.min.x, other.at_end(5.0, 20.0).area.min.x), (90.0, 15.0));
        assert_eq!(one.line(10.0, 10.0).area, rect(10.0, 15.0, 100.0, 10.0));
        assert_eq!((one.text(vec2(20.0, 10.0)).x, other.text(vec2(20.0, 10.0)).x), (10.0, 90.0));
        assert_eq!(one.part(50.0, 20.0).wide(), 0.0);
    }
}
