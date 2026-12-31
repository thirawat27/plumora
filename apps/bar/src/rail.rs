//! The room on a bar: its parts stand one after the other along it. All lengths are in points of a bar with the usual
//! size.

use alovira::{Rect, Vec2, rect, vec2};
use plumora_look::settings::Edge;
use plumora_look::surface::{Area, Edges};

/// Between a bar and the edge of the screen, and on its other side for its shadow.
pub const MARGIN: f32 = 10.0;
/// How high a bar is, or how wide at a side.
pub const DEPTH: f32 = 56.0;
pub const CORNERS: f32 = 16.0;
/// Between the end of a bar and what is on it.
const PADDING: f32 = 8.0;
pub const BUTTON: f32 = 44.0;
/// So much of a bar that has gone away stays at the edge, where the pointer finds it.
const LEFT: f32 = 4.0;

pub fn edges(edge: Edge) -> Edges {
    let has = |other: Edge| edge == other || edge.is_upright() != other.is_upright();
    Edges { bottom: has(Edge::Bottom), top: has(Edge::Top), left: has(Edge::Left), right: has(Edge::Right) }
}

/// Where a bar is on its layer, when so much of it has gone away: 0 is nothing, and 1 all.
pub fn place(layer: Rect, edge: Edge, away: f32) -> Rect {
    let far = away * (DEPTH + 2.0 * MARGIN);
    let by = match edge {
        Edge::Bottom => vec2(0.0, far),
        Edge::Top => vec2(0.0, -far),
        Edge::Left => vec2(-far, 0.0),
        Edge::Right => vec2(far, 0.0),
    };
    layer.shrink(MARGIN).translate(by)
}

/// Where the pointer reaches a bar. The edge of the screen belongs to it, because it is the easiest to hit.
pub fn reach(layer: Rect, edge: Edge, is_away: bool) -> Area {
    let deep = if is_away { LEFT } else { DEPTH + MARGIN };
    let (min, max) = (layer.min, layer.max);
    area(match edge {
        Edge::Bottom => Rect::from_min_max(vec2(min.x, max.y - deep), max),
        Edge::Top => Rect::from_min_max(min, vec2(max.x, min.y + deep)),
        Edge::Left => Rect::from_min_max(min, vec2(min.x + deep, max.y)),
        Edge::Right => Rect::from_min_max(vec2(max.x - deep, min.y), max),
    })
}

pub fn area(place: Rect) -> Area {
    let (x, y) = (place.min.x.round(), place.min.y.round());
    Area::new(x as i32, y as i32, (place.max.x.round() - x) as i32, (place.max.y.round() - y) as i32)
}

#[derive(Clone, Copy, Debug)]
pub struct Rail {
    bar: Rect,
    pub is_upright: bool,
}

impl Rail {
    pub fn new(bar: Rect, edge: Edge) -> Self {
        Self { bar, is_upright: edge.is_upright() }
    }

    /// How much room there is along it.
    pub fn long(&self) -> f32 {
        let long = if self.is_upright { self.bar.height() } else { self.bar.width() };
        long - 2.0 * PADDING
    }

    /// The place of something that begins so far from the start, and is so long.
    pub fn place(&self, start: f32, long: f32) -> Rect {
        let beside = (DEPTH - BUTTON) / 2.0;
        let min = self.bar.min;
        if self.is_upright {
            rect(min.x + beside, min.y + PADDING + start, BUTTON, long)
        } else {
            rect(min.x + PADDING + start, min.y + beside, long, BUTTON)
        }
    }

    /// A line across the bar.
    pub fn line(&self, at: f32) -> (Vec2, Vec2) {
        const HALF: f32 = 13.0;
        let middle = self.place(at, 0.0).center();
        let half = if self.is_upright { vec2(HALF, 0.0) } else { vec2(0.0, HALF) };
        (middle - half, middle + half)
    }
}

#[cfg(test)]
mod tests {
    use alovira::rect;
    use plumora_look::settings::Edge;
    use plumora_look::surface::{Area, Edges};

    use super::{Rail, edges, place, reach};

    #[test]
    fn a_bar_lies_between_the_edges_beside_its_own() {
        assert_eq!(edges(Edge::Bottom), Edges { top: false, bottom: true, left: true, right: true });
        assert_eq!(edges(Edge::Left), Edges { top: true, bottom: true, left: true, right: false });
    }

    #[test]
    fn a_bar_goes_away_over_its_edge() {
        let layer = rect(0.0, 0.0, 1000.0, 76.0);
        assert_eq!(place(layer, Edge::Bottom, 0.0), rect(10.0, 10.0, 980.0, 56.0));
        assert_eq!(place(layer, Edge::Bottom, 1.0), rect(10.0, 86.0, 980.0, 56.0));
        assert_eq!(place(layer, Edge::Top, 1.0).max.y, -10.0);
        assert_eq!(reach(layer, Edge::Bottom, false), Area::new(0, 10, 1000, 66));
        assert_eq!(reach(layer, Edge::Bottom, true), Area::new(0, 72, 1000, 4));
        assert_eq!(reach(rect(0.0, 0.0, 76.0, 700.0), Edge::Right, true), Area::new(72, 0, 4, 700));
    }

    #[test]
    fn parts_stand_along_the_bar() {
        let below = Rail::new(rect(10.0, 10.0, 980.0, 56.0), Edge::Bottom);
        assert_eq!((below.long(), below.place(20.0, 48.0)), (964.0, rect(38.0, 16.0, 48.0, 44.0)));
        let left = Rail::new(rect(10.0, 10.0, 56.0, 680.0), Edge::Left);
        assert_eq!((left.long(), left.place(20.0, 48.0)), (664.0, rect(16.0, 38.0, 44.0, 48.0)));
        let (from, to) = left.line(0.0);
        assert!(from.y == to.y && to.x - from.x == 26.0);
    }
}
