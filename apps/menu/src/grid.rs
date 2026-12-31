//! Where the things of a page are, and how the arrow keys go from one to the next.

use alovira::{Rect, rect};

/// How the things of a page stand: so many beside each other, and so high.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub columns: usize,
    pub high: f32,
}

/// Of the line above a part.
pub const HEADING: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    /// Towards the end of a line, which is at the left where people read from the right.
    On,
    Back,
    First,
    Last,
    /// As far as one sees.
    PageUp,
    PageDown,
}

pub struct Grid {
    /// As if one read from the left, and from the top of the page.
    pub cells: Vec<Rect>,
    /// How far down each heading is.
    pub headings: Vec<f32>,
    pub high: f32,
}

impl Grid {
    /// `parts` are how many things each part has, and whether it has a heading.
    pub fn new(form: Form, wide: f32, parts: &[(usize, bool)]) -> Self {
        let (mut cells, mut headings, mut top) = (Vec::new(), Vec::new(), 0.0);
        let each = wide / form.columns as f32;
        for (count, has_heading) in parts {
            if *has_heading {
                headings.push(top);
                top += HEADING;
            }
            for number in 0..*count {
                let (row, column) = (number / form.columns, number % form.columns);
                cells.push(rect(column as f32 * each, top + row as f32 * form.high, each, form.high));
            }
            top += count.div_ceil(form.columns) as f32 * form.high;
        }
        Self { cells, headings, high: top }
    }

    /// Nothing if there is nothing in this direction. `seen` is how much of the page one sees.
    pub fn go(&self, from: Option<usize>, way: Way, seen: f32) -> Option<usize> {
        let last = self.cells.len().checked_sub(1)?;
        let Some((from, own)) = from.and_then(|from| Some((from, self.cells.get(from)?))) else {
            return Some(if matches!(way, Way::Up | Way::Last) { last } else { 0 });
        };
        let beside = |number: usize| self.cells[number].min.y == own.min.y;
        // The nearest row in this direction, and in it what is closest.
        let row = |far: f32| {
            let there = |cell: &Rect| (cell.min.y - own.min.y) * far.signum();
            let numbers = self.cells.iter().enumerate().filter(|(_, cell)| there(cell) > 0.0);
            let far = |cell: &Rect| {
                let far = (there(cell) - far.abs()).abs();
                (far, (cell.min.x - own.min.x).abs())
            };
            let nearest = numbers.min_by(|(_, one), (_, other)| {
                let (one, other) = (far(one), far(other));
                one.0.total_cmp(&other.0).then(one.1.total_cmp(&other.1))
            });
            nearest.map(|(number, _)| number)
        };
        match way {
            Way::Up => row(-1.0),
            Way::Down => row(1.0),
            Way::PageUp => row(-seen),
            Way::PageDown => row(seen),
            Way::On => Some(from + 1).filter(|next| *next <= last && beside(*next)),
            Way::Back => from.checked_sub(1).filter(|next| beside(*next)),
            Way::First => Some(0),
            Way::Last => Some(last),
        }
    }

    /// How far the page has to be rolled for this one to be seen as a whole.
    pub fn roll_to(&self, number: usize, rolled: f32, seen: f32) -> f32 {
        let Some(cell) = self.cells.get(number) else { return rolled };
        // With what is above the first one.
        let top = if number == 0 { 0.0 } else { cell.min.y };
        rolled.min(top).max(cell.max.y - seen)
    }
}

#[cfg(test)]
mod tests {
    use super::{Form, Grid, HEADING, Way};

    #[test]
    fn keys_go_to_what_lies_there() {
        // Three favorites and, below a heading, three others.
        let grid = Grid::new(Form { columns: 2, high: 48.0 }, 400.0, &[(3, false), (3, true)]);
        let go = |from, way| grid.go(Some(from), way, 96.0);
        assert_eq!((go(0, Way::Down), go(1, Way::Down), go(1, Way::Up)), (Some(2), Some(2), None));
        assert_eq!((go(2, Way::Down), go(4, Way::Up), go(3, Way::Up)), (Some(3), Some(2), Some(2)));
        assert_eq!((go(0, Way::On), go(1, Way::On), go(2, Way::On)), (Some(1), None, None));
        assert_eq!((go(1, Way::Back), go(0, Way::Back), go(3, Way::Back)), (Some(0), None, None));
        assert_eq!((go(4, Way::First), go(0, Way::Last), go(5, Way::Down)), (Some(0), Some(5), None));
        assert_eq!((go(0, Way::PageDown), go(5, Way::PageUp)), (Some(3), Some(2)));
        assert_eq!((grid.go(None, Way::Down, 96.0), grid.go(None, Way::Up, 96.0)), (Some(0), Some(5)));
        assert_eq!((grid.headings.as_slice(), grid.high), ([96.0].as_slice(), 192.0 + HEADING));
        // It was there before the page became shorter.
        assert_eq!(go(99, Way::Down), Some(0));
        assert_eq!(Grid::new(Form { columns: 1, high: 48.0 }, 400.0, &[]).go(None, Way::Down, 96.0), None);
    }

    #[test]
    fn what_is_marked_is_seen() {
        let grid = Grid::new(Form { columns: 1, high: 50.0 }, 400.0, &[(10, true)]);
        assert_eq!(grid.roll_to(0, 90.0, 200.0), 0.0);
        assert_eq!(grid.roll_to(9, 0.0, 200.0), 330.0);
        assert_eq!(grid.roll_to(3, 100.0, 200.0), 100.0);
        assert_eq!(grid.roll_to(99, 100.0, 200.0), 100.0);
    }
}
