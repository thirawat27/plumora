//! What somebody has drawn on a picture, and the way back. All places are pixels of the picture.

use alovira::Vec2;

use crate::picture::Hidden;

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Pen(Vec<Vec2>),
    Line(Vec2, Vec2),
    Arrow(Vec2, Vec2),
    /// Two corners.
    Box(Vec2, Vec2),
    /// What is below can still be read.
    Marker(Vec2, Vec2),
    /// Where it begins, above it.
    Text(Vec2, String),
    Hidden(Hidden),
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
            Shape::Line(from, to) | Shape::Arrow(from, to) | Shape::Box(from, to) | Shape::Marker(from, to) => {
                from.distance(*to) < 2.0
            }
            Shape::Text(_, text) => text.trim().is_empty(),
            Shape::Hidden(hidden) => hidden.area.is_empty(),
        }
    }
}

#[derive(Debug, Default)]
pub struct Marks {
    all: Vec<Mark>,
    /// The last one that was taken back is the last one here.
    undone: Vec<Mark>,
}

impl Marks {
    pub fn all(&self) -> &[Mark] {
        &self.all
    }

    pub fn add(&mut self, mark: Mark) {
        if !mark.is_nothing() {
            self.all.push(mark);
            self.undone.clear();
        }
    }

    pub fn undo(&mut self) {
        self.undone.extend(self.all.pop());
    }

    pub fn redo(&mut self) {
        self.all.extend(self.undone.pop());
    }

    pub fn can_undo(&self) -> bool {
        !self.all.is_empty()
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
    fn a_click_that_draws_nothing_is_no_step() {
        let mut marks = Marks::default();
        marks.add(line(10.0));
        marks.undo();
        marks.add(line(1.0));
        marks.add(Mark { shape: Shape::Text(vec2(0.0, 0.0), "  ".into()), ..line(1.0) });
        assert!(!marks.can_undo() && marks.can_redo());
    }
}
