//! Places that are measured from the side at which lines begin.

use alovira::{Rect, Vec2, vec2};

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

    /// From here to there, all of the height.
    pub fn part(self, from: f32, to: f32) -> Rect {
        let (left, right) = if self.is_mirrored {
            (self.area.max.x - to, self.area.max.x - from)
        } else {
            (self.area.min.x + from, self.area.min.x + to)
        };
        Rect::from_min_max(vec2(left, self.area.min.y), vec2(right.max(left), self.area.max.y))
    }

    /// The same, measured from the other side.
    pub fn at_end(self, from: f32, to: f32) -> Rect {
        self.part(self.wide() - to, self.wide() - from)
    }

    /// Cuts something off at the top.
    pub fn below(self, top: f32) -> Self {
        let min = vec2(self.area.min.x, (self.area.min.y + top).min(self.area.max.y));
        Self { area: Rect::from_min_max(min, self.area.max), ..self }
    }

    pub fn top(self, high: f32) -> Self {
        let max = vec2(self.area.max.x, (self.area.min.y + high).min(self.area.max.y));
        Self { area: Rect::from_min_max(self.area.min, max), ..self }
    }

    pub fn with(self, area: Rect) -> Self {
        Self { area, ..self }
    }

    /// Where a text of this size begins that stands so far from the start, in the middle of the height.
    pub fn text(self, from: f32, size: Vec2) -> Vec2 {
        let left = if self.is_mirrored { self.area.max.x - from - size.x } else { self.area.min.x + from };
        vec2(left.round(), (self.area.center().y - 0.5 * size.y).round())
    }
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::Lay;

    #[test]
    fn a_mirrored_part_lies_at_the_other_side() {
        let area = rect(10.0, 5.0, 100.0, 40.0);
        let (one, other) = (Lay::new(area, false), Lay::new(area, true));
        assert_eq!((one.part(0.0, 20.0).min.x, other.part(0.0, 20.0).min.x), (10.0, 90.0));
        assert_eq!((one.at_end(5.0, 20.0).min.x, other.at_end(5.0, 20.0).min.x), (90.0, 15.0));
        assert_eq!(one.below(10.0).top(10.0).area, rect(10.0, 15.0, 100.0, 10.0));
        assert_eq!(other.text(8.0, vec2(20.0, 10.0)), vec2(82.0, 20.0));
    }
}
