//! Where many things of the same shape are, so that they fill a room as well as they can.

use alovira::{Rect, Vec2, rect, vec2};

/// How things stand beside and below each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub columns: usize,
    /// Of each of them.
    pub size: Vec2,
}

/// The largest that `count` things can be in a room. `most` is their size where there is room enough, and `fixed` is how
/// much of their height is the same however small they are.
pub fn plan(room: Vec2, count: usize, (most, fixed): (Vec2, f32), between: f32) -> Plan {
    let shape = (most.y - fixed) / most.x;
    let of = |columns: usize| {
        let rows = count.div_ceil(columns) as f32;
        let wide = (room.x + between) / columns as f32 - between;
        let high = (room.y + between) / rows - between;
        let wide = wide.min((high - fixed) / shape).clamp(1.0, most.x);
        Plan { columns, size: vec2(wide.floor(), (wide * shape + fixed).floor()) }
    };
    // With as few columns as possible, where more of them make nothing larger.
    let larger = |best: Plan, next: Plan| if next.size.x > best.size.x { next } else { best };
    (2..=count).map(of).fold(of(1), larger)
}

impl Plan {
    /// The same with as many of them beside each other as there is room for.
    pub fn in_rows(self, room: Vec2, count: usize, between: f32) -> Self {
        let fit = ((room.x + between) / (self.size.x + between)) as usize;
        Self { columns: self.columns.max(fit).min(count.max(1)), ..self }
    }

    /// Where this one is, with all of them in the middle of the room, and the last row in the middle of the others.
    pub fn place(&self, room: Rect, count: usize, between: f32, number: usize, is_mirrored: bool) -> Rect {
        let (row, column) = (number / self.columns, number % self.columns);
        let rows = count.div_ceil(self.columns);
        let here = if row + 1 == rows { count - row * self.columns } else { self.columns };
        let column = if is_mirrored { here - 1 - column } else { column };
        let long = |many: usize, one: f32| many as f32 * (one + between) - between;
        let left = room.center().x - long(here, self.size.x) / 2.0 + column as f32 * (self.size.x + between);
        let top = room.center().y - long(rows, self.size.y) / 2.0 + row as f32 * (self.size.y + between);
        rect(left.round(), top.round(), self.size.x, self.size.y)
    }
}

/// Where the arrow keys go from one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Towards the end of a line.
    On,
    Back,
    Up,
    Down,
}

pub fn go(from: Option<usize>, way: Way, columns: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let Some(from) = from else { return Some(0) };
    Some(match way {
        Way::On => (from + 1).min(last),
        Way::Back => from.saturating_sub(1),
        Way::Up => from.checked_sub(columns).unwrap_or(from),
        Way::Down if from / columns == last / columns => from,
        Way::Down => (from + columns).min(last),
    })
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::{Way, go, plan};

    #[test]
    fn things_are_as_large_as_the_room_lets_them() {
        let most = (vec2(400.0, 250.0), 50.0);
        let of = |count| plan(vec2(1000.0, 600.0), count, most, 20.0);
        assert_eq!((of(1).columns, of(1).size), (1, vec2(400.0, 250.0)));
        assert_eq!((of(4).columns, of(4).size), (2, vec2(400.0, 250.0)));
        assert_eq!(of(6).columns, 3);
        for count in 1..60 {
            let (plan, room) = (of(count), rect(0.0, 0.0, 1000.0, 600.0));
            let places: Vec<_> = (0..count).map(|number| plan.place(room, count, 20.0, number, false)).collect();
            for (number, place) in places.iter().enumerate() {
                assert!(place.min.x >= -1.0 && place.max.x <= 1001.0, "{count} {number}: {place:?}");
                assert!(place.min.y >= -1.0 && place.max.y <= 601.0, "{count} {number}: {place:?}");
                assert!(places[..number].iter().all(|other| !other.contains(place.center())));
            }
        }
    }

    #[test]
    fn a_line_begins_where_people_begin_to_read() {
        let (room, plan) =
            (rect(0.0, 0.0, 1000.0, 600.0), plan(vec2(1000.0, 600.0), 5, (vec2(300.0, 200.0), 0.0), 10.0));
        let left = |number, is_mirrored| plan.place(room, 5, 10.0, number, is_mirrored).min.x;
        assert!(left(0, false) < left(1, false) && left(3, false) < left(4, false));
        assert!(left(0, true) > left(1, true) && left(3, true) > left(4, true));
        assert_eq!(left(0, false), left(2, true));
    }

    #[test]
    fn the_arrows_stay_among_them() {
        assert_eq!(go(None, Way::Down, 3, 0), None);
        assert_eq!(go(None, Way::Up, 3, 5), Some(0));
        assert_eq!(go(Some(1), Way::Down, 3, 5), Some(4));
        assert_eq!(go(Some(2), Way::Down, 3, 5), Some(4));
        assert_eq!(go(Some(4), Way::Down, 3, 5), Some(4));
        assert_eq!(go(Some(1), Way::Up, 3, 5), Some(1));
        assert_eq!(go(Some(4), Way::On, 3, 5), Some(4));
        assert_eq!(go(Some(0), Way::Back, 3, 5), Some(0));
    }
}
