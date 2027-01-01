//! Finds room for the things: on the grid of the icons, and never one over another or over the clock.

use alovira::{Rect, Vec2, vec2};
use plumora_look::settings::Thing;

use super::ledger::Mark;
use crate::icons::grid::{Cell, Grid};

/// From the edge of a card to that of its cells.
const AROUND: f32 = 5.0;

/// How many columns and rows a thing takes.
pub fn size(thing: Thing) -> (u32, u32) {
    match thing {
        Thing::Calendar => (3, 3),
        Thing::Coming | Thing::Computer => (3, 2),
        Thing::Music => (3, 1),
        Thing::Note(_) => (2, 2),
    }
}

/// Where a thing stands now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub thing: Thing,
    /// The first of its cells.
    pub cell: Cell,
    pub place: Rect,
}

/// The place of a card whose first cell is this.
pub fn place(grid: &Grid, (column, row): Cell, (wide, high): (u32, u32)) -> Rect {
    let (one, other) = (grid.place((column, row)), grid.place((column + wide - 1, row + high - 1)));
    Rect::from_min_max(vec2(one.min.x.min(other.min.x), one.min.y), vec2(one.max.x.max(other.max.x), other.max.y))
        .shrink(AROUND)
}

/// All of these are there, and nothing else stands on them.
fn fits(grid: &Grid, (column, row): Cell, size: (u32, u32), others: &[Seat]) -> bool {
    let is_over = |other: &Seat| {
        let (wide, high) = self::size(other.thing);
        let apart = |one: u32, long: u32, other: u32, other_long: u32| one + long <= other || other + other_long <= one;
        !apart(column, size.0, other.cell.0, wide) && !apart(row, size.1, other.cell.1, high)
    };
    let has_all = (column..column + size.0).all(|column| (row..row + size.1).all(|row| grid.has((column, row))));
    has_all && !others.iter().any(is_over)
}

/// The cell for it that is the nearest to this one. Nothing where there is no room at all.
pub fn nearest(grid: &Grid, wanted: Cell, size: (u32, u32), others: &[Seat]) -> Option<Cell> {
    let far = |cell: &Cell| {
        let (across, down) = (cell.0.abs_diff(wanted.0), cell.1.abs_diff(wanted.1));
        across * across + down * down
    };
    grid.cells().filter(|cell| fits(grid, *cell, size, others)).min_by_key(far)
}

/// The cell for a card whose corner, where the language begins, is here.
pub fn cell_at(grid: &Grid, place: Rect, is_from_right: bool) -> Cell {
    let one = grid.place((0, 0)).size();
    let start = if is_from_right { place.max.x - one.x / 2.0 } else { place.min.x + one.x / 2.0 };
    grid.at(Vec2::new(start, place.min.y + one.y / 2.0))
}

pub fn mark_of(grid: &Grid, cell: Cell, size: (u32, u32)) -> Mark {
    let of = |at: u32, long: u32, count: u32| {
        let rest = count.saturating_sub(at + long);
        if rest < at { -1 - rest as i32 } else { at as i32 }
    };
    let (columns, rows) = grid.count();
    Mark(of(cell.0, size.0, columns), of(cell.1, size.1, rows))
}

/// The cell that is meant on this grid, which may be smaller than the one before.
fn cell_of(grid: &Grid, mark: Mark, size: (u32, u32)) -> Cell {
    let of = |at: i32, long: u32, count: u32| {
        let last = count.saturating_sub(long) as i32;
        let at = if at < 0 { last.saturating_add(at.saturating_add(1)) } else { at };
        at.clamp(0, last) as u32
    };
    let (columns, rows) = grid.count();
    (of(mark.0, size.0, columns), of(mark.1, size.1, rows))
}

/// Where somebody finds a new thing who has not said where: opposite to the icons, one below the other.
fn usual(grid: &Grid, size: (u32, u32), others: &[Seat]) -> Option<Cell> {
    grid.cells().filter(|cell| fits(grid, *cell, size, others)).min_by_key(|(column, row)| (u32::MAX - column, *row))
}

/// A seat for each of them, in their order. Whoever finds its own place free gets it, and only then the others look for
/// one. A thing for which there is no room has none.
pub fn seats(grid: &Grid, things: &[(Thing, Option<Mark>)]) -> Vec<Seat> {
    let seat = |thing, cell| Seat { thing, cell, place: place(grid, cell, size(thing)) };
    let mut all: Vec<Seat> = Vec::new();
    for (thing, mark) in things {
        let cell = mark.map(|mark| cell_of(grid, mark, size(*thing)));
        if let Some(cell) = cell.filter(|cell| fits(grid, *cell, size(*thing), &all)) {
            all.push(seat(*thing, cell));
        }
    }
    for (thing, mark) in things {
        if all.iter().any(|seat| seat.thing == *thing) {
            continue;
        }
        let size = size(*thing);
        let found = match mark {
            Some(mark) => nearest(grid, cell_of(grid, *mark, size), size, &all),
            None => usual(grid, size, &all),
        };
        all.extend(found.map(|cell| seat(*thing, cell)));
    }
    all
}

#[cfg(test)]
mod tests {
    use alovira::{Rect, rect};
    use plumora_look::settings::Thing;

    use super::{Seat, cell_at, mark_of, nearest, seats, size};
    use crate::icons::grid::Grid;
    use crate::things::ledger::Mark;

    /// Thirteen columns and six rows, as on many laptops.
    fn grid(taken: Vec<Rect>, is_from_right: bool) -> Grid {
        Grid::new(rect(0.0, 0.0, 1366.0, 720.0), taken, is_from_right)
    }

    const ALL: [Thing; 6] =
        [Thing::Calendar, Thing::Coming, Thing::Music, Thing::Computer, Thing::Note(1), Thing::Note(2)];

    fn check(all: &[Seat], room: Rect, clock: Option<Rect>) {
        for (at, one) in all.iter().enumerate() {
            let is_in = one.place.min.x >= room.min.x && one.place.max.x <= room.max.x;
            assert!(is_in && one.place.min.y >= room.min.y && one.place.max.y <= room.max.y, "{one:?}");
            let others = all[at + 1..].iter().map(|other| other.place).chain(clock);
            for other in others {
                let both = one.place.intersect(other);
                assert!(both.width() <= 0.0 || both.height() <= 0.0, "{one:?} over {other:?}");
            }
        }
    }

    #[test]
    fn new_things_stand_opposite_to_the_icons() {
        let clock = rect(1100.0, 10.0, 240.0, 110.0);
        for is_from_right in [false, true] {
            let clock = if is_from_right { rect(26.0, 10.0, 240.0, 110.0) } else { clock };
            let all = seats(&grid(vec![clock], is_from_right), &ALL.map(|thing| (thing, None)));
            assert_eq!(all.len(), ALL.len());
            check(&all, rect(0.0, 0.0, 1366.0, 720.0), Some(clock));
            let is_at_end = if is_from_right { all[0].place.min.x < 20.0 } else { all[0].place.max.x > 1346.0 };
            assert!(is_at_end && all[0].cell.1 == 1, "{all:?}");
        }
    }

    #[test]
    fn they_stay_on_every_screen_and_come_back() {
        let marks = [Mark(-1, 0), Mark(-1, -1), Mark(0, -1), Mark(4, 0), Mark(7, 2), Mark(3, 3)];
        let things: Vec<_> = ALL.into_iter().zip(marks.map(Some)).collect();
        let large = seats(&grid(Vec::new(), false), &things);
        check(&large, rect(0.0, 0.0, 1366.0, 720.0), None);
        for (wide, high) in [(1024.0, 540.0), (700.0, 400.0), (3840.0, 2100.0), (320.0, 240.0), (50.0, 50.0)] {
            let room = rect(0.0, 0.0, wide, high);
            check(&seats(&Grid::new(room, Vec::new(), false), &things), room, None);
        }
        assert_eq!(seats(&grid(Vec::new(), false), &things), large);
        // At the end stays at the end.
        let wide = seats(&Grid::new(rect(0.0, 0.0, 3840.0, 2100.0), Vec::new(), false), &things);
        assert!(wide[0].place.max.x > 3820.0 && wide[1].place.max.y > 2080.0, "{wide:?}");
    }

    #[test]
    fn whoever_had_a_place_keeps_it_from_those_that_look_for_one() {
        let things = [(Thing::Note(2), None), (Thing::Note(1), Some(Mark(-1, 0))), (Thing::Music, Some(Mark(-1, 0)))];
        let all = seats(&grid(Vec::new(), false), &things);
        let of = |thing| all.iter().find(|seat| seat.thing == thing).unwrap().cell;
        assert_eq!(of(Thing::Note(1)), (11, 0));
        assert!(of(Thing::Music) != (10, 0) && of(Thing::Note(2)) != (11, 0), "{all:?}");
    }

    #[test]
    fn a_place_is_remembered_from_the_nearer_edge() {
        let grid = grid(Vec::new(), false);
        for (cell, mark) in
            [((0, 0), Mark(0, 0)), ((10, 3), Mark(-1, -1)), ((9, 1), Mark(-2, 1)), ((5, 2), Mark(5, -2))]
        {
            assert_eq!(mark_of(&grid, cell, (3, 3)), mark);
            assert_eq!(super::cell_of(&grid, mark, (3, 3)), cell);
        }
        assert_eq!(super::cell_of(&grid, Mark(i32::MIN, i32::MAX), (3, 3)), (0, 3));
    }

    #[test]
    fn a_card_goes_to_the_nearest_room() {
        for is_from_right in [false, true] {
            let grid = grid(Vec::new(), is_from_right);
            let other = seats(&grid, &[(Thing::Calendar, Some(Mark(4, 0)))]);
            assert_eq!(cell_at(&grid, other[0].place, is_from_right), (4, 0));
            let beside = nearest(&grid, (5, 1), size(Thing::Note(1)), &other).unwrap();
            assert!(beside == (5, 3) || beside == (7, 1), "{beside:?}");
        }
    }
}
