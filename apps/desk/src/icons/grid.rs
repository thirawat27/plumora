//! Where the icons stand: in columns, from the start of the screen on, each from the top to the bottom.

use alovira::{Rect, Vec2, rect, vec2};

/// So much room an icon and its name take, or a little more.
pub const CELL: Vec2 = Vec2 { x: 100.0, y: 108.0 };
/// Between the icons and the edges.
const AROUND: f32 = 10.0;

/// The number of a column, counted from where the language begins, and of a row.
pub type Cell = (u32, u32);

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    area: Rect,
    columns: u32,
    rows: u32,
    /// No icon stands there, such as below the clock.
    taken: Vec<Rect>,
    is_from_right: bool,
}

impl Grid {
    pub fn new(free: Rect, taken: Vec<Rect>, is_from_right: bool) -> Self {
        let area = free.shrink(AROUND.min(free.width() / 4.0).min(free.height() / 4.0));
        let count = |long: f32, one: f32| ((long / one) as u32).max(1);
        let (columns, rows) = (count(area.width(), CELL.x), count(area.height(), CELL.y));
        Self { area, columns, rows, taken, is_from_right }
    }

    /// How many columns and rows there are.
    pub fn count(&self) -> (u32, u32) {
        (self.columns, self.rows)
    }

    fn step(&self) -> Vec2 {
        vec2(self.area.width() / self.columns as f32, self.area.height() / self.rows as f32)
    }

    pub fn place(&self, (column, row): Cell) -> Rect {
        let step = self.step();
        let column = if self.is_from_right { self.columns.saturating_sub(column + 1) } else { column };
        let (left, top) = (self.area.min.x + column as f32 * step.x, self.area.min.y + row as f32 * step.y);
        rect(left.round(), top.round(), step.x.round(), step.y.round())
    }

    /// The cell in which this is, or the nearest one.
    pub fn at(&self, spot: Vec2) -> Cell {
        let (step, from) = (self.step(), spot - self.area.min);
        // What is less than nothing becomes 0.
        let column = ((from.x / step.x) as u32).min(self.columns - 1);
        let row = ((from.y / step.y) as u32).min(self.rows - 1);
        (if self.is_from_right { self.columns - 1 - column } else { column }, row)
    }

    pub fn has(&self, cell: Cell) -> bool {
        let place = self.place(cell);
        let is_free = |taken: &Rect| {
            place.max.x <= taken.min.x
                || place.min.x >= taken.max.x
                || place.min.y >= taken.max.y
                || place.max.y <= taken.min.y
        };
        cell.0 < self.columns && cell.1 < self.rows && self.taken.iter().all(is_free)
    }

    /// In the order in which they are filled.
    pub fn cells(&self) -> impl Iterator<Item = Cell> {
        let rows = self.rows;
        (0..self.columns).flat_map(move |column| (0..rows).map(move |row| (column, row))).filter(|cell| self.has(*cell))
    }

    /// A cell for each, in their order. `kept` is where they were before, which counts first. Whoever finds no room has
    /// none.
    pub fn lay(&self, kept: &[Option<Cell>]) -> Vec<Option<Cell>> {
        let mut taken: Vec<Cell> = Vec::new();
        let mut cells: Vec<Option<Cell>> = Vec::new();
        for cell in kept {
            let cell = cell.filter(|cell| self.has(*cell) && !taken.contains(cell));
            taken.extend(cell);
            cells.push(cell);
        }
        let mut free = self.cells().filter(|cell| !taken.contains(cell));
        cells.iter_mut().filter(|cell| cell.is_none()).for_each(|cell| *cell = free.next());
        cells
    }

    /// Where these go when somebody takes them so many columns and rows away. They stay as they stand to each other as
    /// long as there is room. `others` stay where they are, and whoever would come to one of them stands beside it.
    pub fn shifted(&self, cells: &[Cell], others: &[Cell], (across, down): (i32, i32)) -> Vec<Cell> {
        let within = |by: i32, all: &dyn Fn(&Cell) -> u32, count: u32| {
            let least = cells.iter().map(all).min().unwrap_or(0) as i32;
            let most = cells.iter().map(all).max().unwrap_or(0) as i32;
            by.max(-least).min((count as i32 - 1 - most).max(-least))
        };
        let across = within(across, &|cell| cell.0, self.columns);
        let down = within(down, &|cell| cell.1, self.rows);
        let mut taken = others.to_vec();
        let mut found = Vec::new();
        for (column, row) in cells {
            let wanted = (column.saturating_add_signed(across), row.saturating_add_signed(down));
            let far = |cell: &Cell| {
                let (across, down) = (cell.0.abs_diff(wanted.0), cell.1.abs_diff(wanted.1));
                across * across + down * down
            };
            let cell = self.cells().filter(|cell| !taken.contains(cell)).min_by_key(far).unwrap_or((*column, *row));
            taken.push(cell);
            found.push(cell);
        }
        found
    }

    /// The one to which an arrow leads: the nearest in this direction, and rather straight on than beside.
    pub fn beside(&self, from: Cell, all: &[Cell], (across, down): (i32, i32)) -> Option<Cell> {
        // On the screen the columns can go the other way.
        let across = if self.is_from_right { -across } else { across };
        let far = |cell: &&Cell| {
            let (x, y) = (cell.0 as i32 - from.0 as i32, cell.1 as i32 - from.1 as i32);
            let (ahead, beside) = if across == 0 { (y * down, x.abs()) } else { (x * across, y.abs()) };
            (ahead > 0).then_some(ahead + 3 * beside)
        };
        all.iter().filter(|cell| far(cell).is_some()).min_by_key(far).copied()
    }
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::Grid;

    fn grid() -> Grid {
        // Four columns and three rows.
        Grid::new(rect(0.0, 0.0, 440.0, 360.0), Vec::new(), false)
    }

    #[test]
    fn icons_fill_one_column_after_the_other() {
        let cells: Vec<_> = grid().cells().take(4).collect();
        assert_eq!((cells, grid().cells().count()), (vec![(0, 0), (0, 1), (0, 2), (1, 0)], 12));
        assert!(grid().place((0, 0)).min.x < grid().place((1, 0)).min.x);
        let mirrored = Grid::new(rect(0.0, 0.0, 440.0, 360.0), Vec::new(), true);
        assert!(mirrored.place((0, 0)).min.x > mirrored.place((1, 0)).min.x);
        for grid in [grid(), mirrored] {
            assert!(grid.cells().all(|cell| grid.at(grid.place(cell).center()) == cell));
            assert!(grid.has(grid.at(vec2(-50.0, 9000.0))));
        }
    }

    #[test]
    fn whoever_had_a_place_keeps_it() {
        let kept = [None, Some((0, 0)), Some((0, 0)), Some((9, 9)), Some((2, 1))];
        let cells = grid().lay(&kept);
        assert_eq!(cells, [Some((0, 1)), Some((0, 0)), Some((0, 2)), Some((1, 0)), Some((2, 1))]);
        let full = grid().lay(&[None; 14]);
        assert_eq!(full.iter().filter(|cell| cell.is_none()).count(), 2);
    }

    #[test]
    fn no_icon_stands_below_the_clock() {
        let grid = Grid::new(rect(0.0, 0.0, 440.0, 360.0), vec![rect(300.0, 0.0, 140.0, 50.0)], false);
        assert!(!grid.has((3, 0)) && grid.has((3, 1)) && grid.has((1, 0)));
        assert_eq!(grid.lay(&[Some((3, 0))]), [Some((0, 0))]);
    }

    #[test]
    fn several_go_together_and_push_nobody_away() {
        let grid = grid();
        assert_eq!(grid.shifted(&[(0, 0), (1, 1)], &[], (1, 1)), [(1, 1), (2, 2)]);
        // As far as the edge lets them, and still as they stood.
        assert_eq!(grid.shifted(&[(0, 0), (1, 1)], &[], (9, -9)), [(2, 0), (3, 1)]);
        let beside = grid.shifted(&[(0, 0)], &[(2, 0)], (2, 0))[0];
        assert!(beside != (2, 0) && beside.0.abs_diff(2) + beside.1 == 1, "{beside:?}");
        // One of them may go where another one of them has been.
        assert_eq!(grid.shifted(&[(0, 0), (0, 1)], &[], (0, 1)), [(0, 1), (0, 2)]);
        let others: Vec<_> = grid.cells().skip(1).collect();
        assert_eq!(grid.shifted(&[(0, 0)], &others, (1, 0)), [(0, 0)]);
    }

    #[test]
    fn arrows_go_to_the_next_icon() {
        let all = [(0, 0), (0, 2), (1, 1), (2, 0)];
        assert_eq!(grid().beside((0, 0), &all, (0, 1)), Some((0, 2)));
        assert_eq!(grid().beside((0, 0), &all, (1, 0)), Some((2, 0)));
        assert_eq!(grid().beside((0, 0), &all, (-1, 0)), None);
        let mirrored = Grid::new(rect(0.0, 0.0, 440.0, 360.0), Vec::new(), true);
        assert_eq!(mirrored.beside((0, 0), &all, (-1, 0)), Some((2, 0)));
    }

    #[test]
    fn the_smallest_screen_has_a_cell() {
        for size in [1.0, 60.0, 101.0] {
            let grid = Grid::new(rect(0.0, 0.0, size, size), Vec::new(), false);
            assert_eq!((grid.cells().count(), grid.at(vec2(500.0, -3.0))), (1, (0, 0)));
        }
    }
}
