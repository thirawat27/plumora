//! What somebody has drawn on a picture or on the screen, and the way back. All places are pixels of the picture, or points
//! of the screen.

use std::f32::consts::FRAC_PI_4;

use alovira::{Vec2, vec2};

use crate::picture::Hidden;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Pen(Vec<Vec2>),
    Line(Vec2, Vec2),
    Arrow(Vec2, Vec2),
    /// Two corners.
    Box(Vec2, Vec2),
    /// Two corners of the box around it.
    Ellipse(Vec2, Vec2),
    /// What is below can still be read.
    Marker(Vec2, Vec2),
    /// Where it begins, above it.
    Text(Vec2, String),
    Hidden(Hidden),
}

impl Shape {
    /// The pointer is here now.
    pub fn go_on(&mut self, at: Vec2) {
        match self {
            Self::Pen(all) => {
                if all.last().is_none_or(|last| last.distance(at) >= 1.5) {
                    all.push(at);
                }
            }
            Self::Line(_, to) | Self::Arrow(_, to) | Self::Box(_, to) | Self::Ellipse(_, to) | Self::Marker(_, to) => {
                *to = at;
            }
            Self::Text(..) | Self::Hidden(_) => {}
        }
    }

    /// Where it ends when it is to be regular: a circle, a square, or a line that is level, upright or between the two.
    pub fn even(&self, at: Vec2) -> Vec2 {
        match self {
            Self::Box(from, _) | Self::Ellipse(from, _) => {
                let by = at - *from;
                let long = by.x.abs().max(by.y.abs());
                *from + vec2(long.copysign(by.x), long.copysign(by.y))
            }
            Self::Line(from, _) | Self::Arrow(from, _) | Self::Marker(from, _) => {
                let by = at - *from;
                let angle = (by.y.atan2(by.x) / FRAC_PI_4).round() * FRAC_PI_4;
                *from + vec2(angle.cos(), angle.sin()) * from.distance(at)
            }
            Self::Pen(_) | Self::Text(..) | Self::Hidden(_) => at,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub shape: Shape,
    pub color: [u8; 3],
    /// How thick a line is.
    pub thick: f32,
}

impl Mark {
    /// Whether nobody would see it.
    pub fn is_nothing(&self) -> bool {
        match &self.shape {
            Shape::Pen(points) => points.is_empty(),
            Shape::Line(from, to)
            | Shape::Arrow(from, to)
            | Shape::Box(from, to)
            | Shape::Ellipse(from, to)
            | Shape::Marker(from, to) => from.distance(*to) < 2.0,
            Shape::Text(_, text) => text.trim().is_empty(),
            Shape::Hidden(hidden) => hidden.area.is_empty(),
        }
    }
}

impl AsRef<Self> for Mark {
    fn as_ref(&self) -> &Self {
        self
    }
}

#[derive(Debug)]
pub struct Marks<T = Mark> {
    all: Vec<T>,
    /// The last one that was taken back is the last one here.
    undone: Vec<T>,
    /// What was there before somebody has taken everything away at once.
    cleared: Vec<T>,
}

impl<T> Default for Marks<T> {
    fn default() -> Self {
        Self { all: Vec::new(), undone: Vec::new(), cleared: Vec::new() }
    }
}

impl<T: AsRef<Mark>> Marks<T> {
    pub fn all(&self) -> &[T] {
        &self.all
    }

    pub fn all_mut(&mut self) -> &mut [T] {
        &mut self.all
    }

    pub fn add(&mut self, mark: T) {
        if !mark.as_ref().is_nothing() {
            self.all.push(mark);
            self.undone.clear();
            self.cleared.clear();
        }
    }

    pub fn undo(&mut self) {
        match self.all.pop() {
            Some(last) => self.undone.push(last),
            None => self.all.append(&mut self.cleared),
        }
    }

    /// Takes everything away, as one step.
    pub fn clear(&mut self) {
        if !self.all.is_empty() {
            self.cleared = std::mem::take(&mut self.all);
            self.undone.clear();
        }
    }

    /// Only these stay, and there is no way back to the others.
    pub fn retain(&mut self, stays: impl FnMut(&T) -> bool) {
        self.all.retain(stays);
    }

    pub fn redo(&mut self) {
        self.all.extend(self.undone.pop());
    }

    pub fn can_undo(&self) -> bool {
        !self.all.is_empty() || !self.cleared.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use alovira::vec2;

    use super::{Mark, Marks, Shape};

    fn line(long: f32) -> Mark {
        Mark { shape: Shape::Line(vec2(0.0, 0.0), vec2(long, 0.0)), color: [0; 3], thick: 3.0 }
    }

    #[test]
    fn everything_can_be_taken_back_and_done_again() {
        let mut marks = Marks::default();
        marks.undo();
        marks.redo();
        [10.0, 20.0, 30.0].into_iter().for_each(|long| marks.add(line(long)));
        marks.undo();
        marks.undo();
        assert_eq!(marks.all(), [line(10.0)]);
        marks.redo();
        assert_eq!((marks.all(), marks.can_redo()), (&[line(10.0), line(20.0)][..], true));
        // From here on it goes another way.
        marks.add(line(40.0));
        assert!(!marks.can_redo() && marks.can_undo());
        marks.redo();
        assert_eq!(marks.all().len(), 3);
    }

    #[test]
    fn taking_everything_away_is_one_step() {
        let mut marks = Marks::default();
        marks.clear();
        assert!(!marks.can_undo());
        [10.0, 20.0].into_iter().for_each(|long| marks.add(line(long)));
        marks.undo();
        marks.clear();
        assert_eq!((marks.all().len(), marks.can_undo(), marks.can_redo()), (0, true, false));
        marks.undo();
        assert_eq!(marks.all(), [line(10.0)]);
        // After something new there is no way back behind it.
        marks.clear();
        marks.add(line(30.0));
        marks.undo();
        marks.undo();
        assert!(marks.all().is_empty() && !marks.can_undo() && marks.can_redo());
    }

    #[test]
    fn regular_shapes_follow_the_pointer() {
        let from = vec2(10.0, 10.0);
        assert_eq!(Shape::Ellipse(from, from).even(vec2(30.0, 5.0)), vec2(30.0, -10.0));
        assert_eq!(Shape::Box(from, from).even(vec2(0.0, 40.0)), vec2(-20.0, 40.0));
        let end = Shape::Arrow(from, from).even(vec2(110.0, 14.0));
        assert!((end.y - 10.0).abs() < 0.01 && (end.x - 110.0).abs() < 1.0, "{end:?}");
        assert_eq!(Shape::Pen(vec![from]).even(vec2(7.0, 8.0)), vec2(7.0, 8.0));
        let mut pen = Shape::Pen(vec![from]);
        [vec2(10.5, 10.0), vec2(14.0, 10.0)].into_iter().for_each(|at| pen.go_on(at));
        assert_eq!(pen, Shape::Pen(vec![from, vec2(14.0, 10.0)]));
    }

    #[test]
    fn a_click_that_draws_nothing_is_no_step() {
        let mut marks = Marks::default();
        marks.add(line(10.0));
        marks.undo();
        marks.add(line(1.0));
        marks.add(Mark { shape: Shape::Text(vec2(0.0, 0.0), "  ".into()), ..line(1.0) });
        assert!(!marks.can_undo() && marks.can_redo());
    }
}
