//! Where something large stands that opens from a bar, such as the start menu: beside the part of the bar that opens it.

use alovira::{Rect, rect};
use plumora_settings::{Bar, Edge, Hides, Part};

/// Around it.
const GAP: f32 = 10.0;
/// So much of the screen belongs to a bar of the usual size.
const BAR: f32 = 66.0;

/// The bars of a screen. The first one at an edge counts, and there is always one.
pub fn bars(all: Vec<Bar>, screen: &str) -> Vec<Bar> {
    let mut own: Vec<Bar> = Vec::new();
    for bar in all {
        if (screen.is_empty() || bar.is_on(screen)) && !own.iter().any(|known| known.edge == bar.edge) {
            own.push(bar);
        }
    }
    if own.is_empty() {
        own.push(Bar::default());
    }
    own
}

/// What the bars leave of the layer. For those that never go away the window manager has done that already.
pub fn free(layer: Rect, bars: &[Bar]) -> Rect {
    let deep = |edge: Edge| {
        let bar = bars.iter().find(|bar| bar.edge == edge && bar.hides != Hides::Never);
        bar.map_or(0.0, |bar| BAR * bar.zoom())
    };
    let (left, top) = (layer.min.x + deep(Edge::Left), layer.min.y + deep(Edge::Top));
    let (right, bottom) = (layer.max.x - deep(Edge::Right), layer.max.y - deep(Edge::Bottom));
    rect(left, top, (right - left).max(1.0), (bottom - top).max(1.0))
}

/// How far something is along its room: at the beginning, in the middle or at the end.
fn along(from: f32, room: f32, size: f32, group: usize) -> f32 {
    from + (room - size) * group as f32 / 2.0
}

/// All the room that there is for it.
pub fn room(free: Rect) -> Rect {
    free.shrink(GAP.min(free.width() / 4.0).min(free.height() / 4.0))
}

/// It opens from the first of these parts that a bar has, or else from `usual`: 0 is the beginning of a bar, 1 its middle,
/// and 2 its end. It is as large as it wants to be, or as there is room.
pub fn place(free: Rect, bars: &[Bar], is_from_right: bool, size: (f32, f32), (from, usual): (&[Part], usize)) -> Rect {
    let room = room(free);
    let (wide, high) = (size.0.min(room.width()), size.1.min(room.height()));
    let has = |part: &Part| {
        bars.iter().find_map(|bar| Some((bar.edge, bar.parts.iter().position(|parts| parts.contains(part))?)))
    };
    let start = from.iter().find_map(has);
    let (edge, group) = start.unwrap_or((bars.first().map_or(Edge::Bottom, |bar| bar.edge), usual));
    let beside = if is_from_right { 2 - group } else { group };
    let (across, down) = match edge {
        Edge::Bottom => (beside, 2),
        Edge::Top => (beside, 0),
        Edge::Left => (0, group),
        Edge::Right => (2, group),
    };
    let (x, y) = (along(room.min.x, room.width(), wide, across), along(room.min.y, room.height(), high, down));
    rect(x.round(), y.round(), wide, high)
}

#[cfg(test)]
mod tests {
    use alovira::{Rect, rect};
    use plumora_settings::{Bar, Edge, Hides, Part};

    use super::{bars, free, place};

    fn at(size: (f32, f32), bar: Bar, is_from_right: bool) -> Rect {
        let bars = [bar];
        let free = free(rect(0.0, 0.0, size.0, size.1), &bars);
        place(free, &bars, is_from_right, (620.0, 500.0), (&[Part::Start], 0))
    }

    #[test]
    fn it_can_stand_at_the_end() {
        let (free, all) = (rect(0.0, 0.0, 1024.0, 534.0), &[Part::Clock, Part::Status][..]);
        let at = |bar: Bar, is_from_right| place(free, &[bar], is_from_right, (700.0, 900.0), (all, 2));
        assert_eq!(at(Bar::default(), false), rect(314.0, 10.0, 700.0, 514.0));
        assert_eq!(at(Bar::default(), true), rect(10.0, 10.0, 700.0, 514.0));
        let without = Bar { parts: [vec![Part::Start], vec![], vec![]], ..Bar::default() };
        assert_eq!(at(without, false).max.x, 1014.0);
        let first = Bar { parts: [vec![Part::Status], vec![], vec![]], ..Bar::default() };
        assert_eq!(at(first, false).min.x, 10.0);
    }

    #[test]
    fn it_stands_beside_the_button() {
        let small = (1366.0, 768.0);
        assert_eq!(at(small, Bar::default(), false), rect(10.0, 192.0, 620.0, 500.0));
        assert_eq!(at(small, Bar::default(), true), rect(736.0, 192.0, 620.0, 500.0));
        let top = Bar { edge: Edge::Top, ..Bar::default() };
        assert_eq!(at(small, top, false), rect(10.0, 76.0, 620.0, 500.0));
        let right = Bar { edge: Edge::Right, ..Bar::default() };
        assert_eq!(at(small, right, true), rect(670.0, 10.0, 620.0, 500.0));
        let middle = Bar { parts: [vec![], vec![Part::Start], vec![]], ..Bar::default() };
        assert_eq!(at(small, middle, false), rect(373.0, 192.0, 620.0, 500.0));
        // The window manager keeps this one free.
        let stays = Bar { hides: Hides::Never, ..Bar::default() };
        assert_eq!(at((1366.0, 702.0), stays, false), rect(10.0, 192.0, 620.0, 500.0));
    }

    #[test]
    fn it_fits_on_every_screen() {
        for size in [(1024.0, 600.0), (640.0, 480.0), (300.0, 200.0), (1.0, 1.0)] {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                let place = at(size, Bar { edge, ..Bar::default() }, false);
                assert!(place.width() > 0.0 && place.height() > 0.0, "{size:?} {place:?}");
                assert!(place.min.x >= 0.0 && place.min.y >= 0.0, "{size:?} {place:?}");
            }
        }
    }

    #[test]
    fn each_screen_has_its_own_bars() {
        let bar = |edge, screen: &str| Bar { edge, screen: Some(screen.into()), ..Bar::default() };
        let all = vec![bar(Edge::Top, "A"), bar(Edge::Left, "B"), bar(Edge::Top, "A")];
        assert_eq!(bars(all.clone(), "A").len(), 1);
        assert_eq!(bars(all.clone(), "B")[0].edge, Edge::Left);
        assert_eq!(bars(all, "C"), [Bar::default()]);
    }
}
