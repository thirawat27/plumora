//! Choosing a part of a picture: which edges the pointer takes, and what becomes of the part then. All in pixels.

use plumora_base::Area;

/// The edges that follow the pointer. With none of them the whole part moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grip {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// What can be taken at a point, that far beside an edge.
pub fn grip(area: Area, (x, y): (i32, i32), reach: i32) -> Option<Grip> {
    let (right, bottom) = (area.x + area.width, area.y + area.height);
    let is_near = |edge: i32, at: i32| (edge - at).abs() <= reach;
    let is_between = |from: i32, to: i32, at: i32| (from - reach..=to + reach).contains(&at);
    if !is_between(area.x, right, x) || !is_between(area.y, bottom, y) {
        return None;
    }
    let (left, right) = nearer(area.x, right, x, is_near);
    let (top, bottom) = nearer(area.y, bottom, y, is_near);
    Some(Grip { left, right, top, bottom })
}

/// A small part has both edges near.
fn nearer(low: i32, high: i32, at: i32, is_near: impl Fn(i32, i32) -> bool) -> (bool, bool) {
    let is_low = (at - low).abs() <= (high - at).abs();
    (is_low && is_near(low, at), !is_low && is_near(high, at))
}

/// The part between two points, inside of a picture of this size.
pub fn between(one: (i32, i32), other: (i32, i32), size: (i32, i32)) -> Area {
    let within = |(x, y): (i32, i32)| (x.clamp(0, size.0), y.clamp(0, size.1));
    let (one, other) = (within(one), within(other));
    let (x, y) = (one.0.min(other.0), one.1.min(other.1));
    Area::new(x, y, one.0.max(other.0) - x, one.1.max(other.1) - y)
}

/// After the pointer has gone so far with these edges. One that goes over the other takes its place.
pub fn pulled(area: Area, grip: Grip, by: (i32, i32), size: (i32, i32)) -> Area {
    if grip == Grip::default() {
        return moved(area, by, size);
    }
    let on = |is: bool, by: i32| if is { by } else { 0 };
    let one = (area.x + on(grip.left, by.0), area.y + on(grip.top, by.1));
    let other = (area.x + area.width + on(grip.right, by.0), area.y + area.height + on(grip.bottom, by.1));
    let is = between(one, other, size);
    // Nothing is no part any more.
    Area { width: is.width.max(1), height: is.height.max(1), x: is.x.min(size.0 - 1), y: is.y.min(size.1 - 1) }
}

/// As large as before, and still inside of the picture.
pub fn moved(area: Area, by: (i32, i32), size: (i32, i32)) -> Area {
    let x = (area.x + by.0).clamp(0, (size.0 - area.width).max(0));
    let y = (area.y + by.1).clamp(0, (size.1 - area.height).max(0));
    Area { x, y, ..area }
}

#[cfg(test)]
mod tests {
    use plumora_base::Area;

    use super::{Grip, between, grip, moved, pulled};

    const SIZE: (i32, i32) = (1000, 600);
    const PART: Area = Area::new(100, 100, 200, 50);

    #[test]
    fn a_part_lies_between_two_points_in_any_order() {
        assert_eq!(between((300, 150), (100, 100), SIZE), PART);
        assert_eq!(between((100, 150), (300, 100), SIZE), PART);
        assert_eq!(between((-20, 580), (30, 900), SIZE), Area::new(0, 580, 30, 20));
    }

    #[test]
    fn the_pointer_takes_what_is_nearest() {
        let none = Grip::default();
        assert_eq!(grip(PART, (200, 125), 6), Some(none));
        assert_eq!(grip(PART, (97, 125), 6), Some(Grip { left: true, ..none }));
        assert_eq!(grip(PART, (303, 153), 6), Some(Grip { right: true, bottom: true, ..none }));
        assert_eq!(grip(PART, (90, 125), 6), None);
        // All edges of a tiny one are near.
        let tiny = Area::new(10, 10, 4, 4);
        assert_eq!(grip(tiny, (15, 9), 6), Some(Grip { right: true, top: true, ..none }));
    }

    #[test]
    fn edges_can_go_over_each_other() {
        let left = Grip { left: true, ..Grip::default() };
        assert_eq!(pulled(PART, left, (-50, 30), SIZE), Area::new(50, 100, 250, 50));
        assert_eq!(pulled(PART, left, (260, 0), SIZE), Area::new(300, 100, 60, 50));
        assert_eq!(pulled(PART, left, (200, 0), SIZE), Area::new(300, 100, 1, 50));
        assert_eq!(pulled(PART, left, (-900, 0), SIZE), Area::new(0, 100, 300, 50));
        assert_eq!(pulled(PART, Grip::default(), (-900, 7), SIZE), Area::new(0, 107, 200, 50));
        assert_eq!(moved(PART, (5000, 5000), SIZE), Area::new(800, 550, 200, 50));
    }
}
