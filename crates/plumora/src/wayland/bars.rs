//! The bars as surfaces: which of them there are, where they stand, and when they go away.

use super::*;
use crate::bars::{Bar, COVERED, Edge, NEVER};
use crate::shell::Sides;

/// The bars as they were set up last.
#[derive(Default)]
pub(super) struct Bars {
    /// Those of each screen, in the order in which they take their room.
    open: Vec<(u32, Vec<Face>)>,
    /// Those that are out of the way.
    tucked: Vec<(u32, Edge)>,
    /// Those that a window covers, as our labwc tells it. Another compositor says nothing.
    covered: Vec<(u32, Edge)>,
    is_told: bool,
    /// The one that has the keyboard.
    with_keys: Option<(u32, Edge)>,
}

/// What the surface of a bar is like.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    edge: Edge,
    hides: usize,
    size: u32,
}

impl Face {
    fn of(bar: &Bar) -> Self {
        Self { edge: bar.edge, hides: bar.hides, size: bar.size }
    }
}

impl Bars {
    pub(super) fn forget(&mut self, spot: Spot) {
        let is_other = |(screen, edge): &(u32, Edge)| (*screen, *edge) != (spot.screen, spot.edge);
        self.tucked.retain(is_other);
        self.covered.retain(is_other);
    }
}

pub(super) fn anchor_of(edges: &[Edge]) -> Anchor {
    edges.iter().fold(Anchor::empty(), |all, edge| {
        all | match edge {
            Edge::Bottom => Anchor::Bottom,
            Edge::Top => Anchor::Top,
            Edge::Left => Anchor::Left,
            Edge::Right => Anchor::Right,
        }
    })
}

/// The edge of a bar and the two that it touches with its ends.
pub(super) fn anchor_of_bar(edge: Edge) -> Anchor {
    let ends = if edge.is_upright() { Anchor::Top | Anchor::Bottom } else { Anchor::Left | Anchor::Right };
    anchor_of(&[edge]) | ends
}

fn set_away(layer: &Larger, away: Sides) {
    let [top, right, bottom, left] = away.whole();
    layer.set_margin(top, right, bottom, left);
}

/// Whether new bars can come while the old ones are still there. One at the same edge would lie on the old one, and
/// two that meet in a corner know only without the old ones how long they are.
fn can_follow(old: &[Edge], new: &[Edge]) -> bool {
    let meet = new.iter().any(|edge| edge.is_upright()) && new.iter().any(|edge| !edge.is_upright());
    !new.is_empty() && !meet && new.iter().all(|edge| !old.contains(edge))
}

impl Desktop {
    /// Puts a view where the bars leave room for it.
    pub(super) fn stand(&self, layer: &Larger, view: View, screen: Option<u32>) {
        let stand = self.shell.stand(view, screen.unwrap_or(self.shell.bars.used));
        layer.set_anchor(anchor_of(&stand.edges));
        set_away(layer, stand.away);
    }

    /// The icons make room for bars that go away only below windows. The things do the same, see `follow_things`.
    pub(super) fn stand_on_desk(&self, layer: &Larger, screen: u32) {
        set_away(layer, self.shell.away_on_desk(screen));
    }

    /// Opens the bars that the person wants, and closes the others.
    pub(super) fn open_bars(&mut self, handle: &QueueHandle<Self>) {
        if self.shell.login.is_some() {
            return;
        }
        let style = &self.shell.style;
        let needs_names = !style.own_bars.is_empty() || style.bar_screens != 0;
        let screens: Vec<(u32, bool)> =
            self.screens.iter().map(|(number, _, name)| (*number, name.is_empty())).collect();
        self.bars.open.retain(|(known, _)| screens.iter().any(|(number, _)| number == known));
        // The compositor says at once how its screens are called.
        if needs_names && screens.iter().any(|(_, is_nameless)| *is_nameless) {
            return;
        }
        for (screen, _) in screens {
            let bars = self.shell.bars_on(screen);
            let wanted: Vec<Face> = bars.iter().map(Face::of).collect();
            let place = self.bars.open.iter().position(|(known, _)| *known == screen);
            let there = place.map(|place| self.bars.open.swap_remove(place).1);
            self.bars.open.push((screen, wanted.clone()));
            if there.as_ref() == Some(&wanted) {
                continue;
            }
            for pane in self.panes.iter().filter(|pane| pane.spot == Spot::on(View::Icons, screen)) {
                self.stand_on_desk(&pane.layer, screen);
                pane.say();
            }
            let edges = |faces: &[Face]| faces.iter().map(|face| face.edge).collect::<Vec<_>>();
            if there.as_ref().is_some_and(|there| edges(there) == edges(&wanted)) {
                bars.iter().for_each(|bar| self.dress_bar(screen, bar));
                continue;
            }
            // They take their room in the order in which they came. The old ones stay until the new ones are there,
            // where that shows nothing wrong meanwhile.
            if there.is_some_and(|there| can_follow(&edges(&there), &edges(&wanted))) {
                let until =
                    wanted.iter().map(|bar| Spot { view: View::Bar, screen, edge: bar.edge }).collect();
                self.retire(&self.spots_of_bars(screen), until, handle);
                self.shell.forget_peek(screen);
            } else {
                self.close_bars(screen);
            }
            for bar in &bars {
                self.open(Spot { view: View::Bar, screen, edge: bar.edge }, handle);
            }
            // The keyboard on the screen stands beside them, and comes again after them.
            if !bars.is_empty() && self.panes.iter().any(|pane| pane.spot.view == View::Board) {
                self.close(View::Board.into());
            }
        }
    }

    fn spots_of_bars(&self, screen: u32) -> Vec<Spot> {
        let is_it = |spot: &Spot| spot.view == View::Bar && spot.screen == screen;
        self.panes.iter().map(|pane| pane.spot).filter(is_it).collect()
    }

    pub(super) fn close_bars(&mut self, screen: u32) {
        self.spots_of_bars(screen).into_iter().for_each(|spot| self.close(spot));
        // Nobody tells that the pointer has left what is gone.
        self.shell.forget_peek(screen);
    }

    /// Gives the surface of a bar its size, its room and its place.
    fn dress_bar(&mut self, screen: u32, bar: &Bar) {
        let is_tucked = self.bars.tucked.contains(&(screen, bar.edge)) && bar.hides != NEVER;
        if !is_tucked {
            self.bars.tucked.retain(|known| *known != (screen, bar.edge));
        }
        let away = self.shell.margins_of_bar(screen, bar, is_tucked);
        let spot = Spot { view: View::Bar, screen, edge: bar.edge };
        let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) else { return };
        pane.zoom = bar.zoom();
        // `size` asks for the bar that is drawn now.
        (self.shell.here, self.shell.bars.now) = (screen, bar.edge);
        self.fit(spot, |_, pane| {
            pane.layer.set_exclusive_zone(if bar.hides == NEVER { bar.zone() as i32 } else { 0 });
            set_away(&pane.layer, away);
        });
    }

    /// Sets up the surface of a bar that has just been made.
    pub(super) fn begin_bar(&self, spot: Spot, layer: &Larger) -> f32 {
        let bars = self.shell.bars_on(spot.screen);
        let Some(bar) = bars.iter().find(|bar| bar.edge == spot.edge) else { return 1.0 };
        // Windows end beside the bar, unless it goes away. While the old ones are still there it does not care for
        // their room, and gets its own from `give_room`.
        if self.is_awaited(spot) {
            layer.set_exclusive_zone(-1);
        } else if bar.hides == NEVER {
            layer.set_exclusive_zone(bar.zone() as i32);
        }
        set_away(layer, self.shell.margins_of_bar(spot.screen, bar, false));
        bar.zoom()
    }

    /// The windows make room for a bar now.
    pub(super) fn give_room(&self, spot: Spot) {
        let bars = self.shell.bars_on(spot.screen);
        let bar = bars.iter().find(|bar| bar.edge == spot.edge);
        let pane = self.panes.iter().find(|pane| pane.spot == spot);
        if let (Some(bar), Some(pane)) = (bar, pane) {
            pane.layer.set_exclusive_zone(if bar.hides == NEVER { bar.zone() as i32 } else { 0 });
            pane.say();
        }
    }

    /// Our labwc says that a window covers a bar, or no longer does.
    pub(super) fn cover_bar(&mut self, screen: &str, edge: &str, is_covered: bool) {
        let edge = match edge {
            "b" => Edge::Bottom,
            "t" => Edge::Top,
            "l" => Edge::Left,
            "r" => Edge::Right,
            _ => return,
        };
        let number = self.screens.iter().find(|(.., name)| name == screen).map(|(number, ..)| *number);
        let Some(number) = number else { return };
        self.bars.is_told = true;
        self.bars.covered.retain(|known| *known != (number, edge));
        if is_covered {
            self.bars.covered.push((number, edge));
        }
    }

    /// Whether a window is where a bar wants to be. Without word from the compositor only one counts that
    /// is as large as the screen.
    fn is_covered(&self, screen: u32, edge: Edge) -> bool {
        if self.bars.is_told {
            return self.bars.covered.contains(&(screen, edge));
        }
        let is_large = |window: &Window| (window.large || window.full) && !window.hidden && !window.away;
        self.shell.windows.iter().any(|window| is_large(window) && window.screens.contains(&screen))
    }

    /// While a program is dragged its bar has the keyboard, so that Escape comes there. Where something else has it,
    /// the key comes all the same.
    pub(super) fn lend_keys(&mut self) {
        let is_free = self.shell.open.is_none() && !self.shell.desk.has_keyboard && !self.shell.is_in_bar;
        let wanted = self.shell.carrying().filter(|_| is_free);
        let before = std::mem::replace(&mut self.bars.with_keys, wanted);
        if before == wanted {
            return;
        }
        for (bar, keys) in [(before, KeyboardInteractivity::None), (wanted, KeyboardInteractivity::Exclusive)]
        {
            let Some((screen, edge)) = bar else { continue };
            let spot = Spot { view: View::Bar, screen, edge };
            // The key for the bar was pressed meanwhile.
            if Some(spot) == self.reach.bar {
                continue;
            }
            if let Some(pane) = self.panes.iter().find(|pane| pane.spot == spot) {
                pane.layer.set_keyboard_interactivity(keys);
                pane.say();
            }
        }
    }

    /// Takes the bars away that nobody uses, if the person wants that. A few points of them stay at the edge,
    /// which the pointer finds.
    pub(super) fn tuck_bars(&mut self) {
        let in_use = matches!(
            self.shell.open,
            Some(View::Start | View::Quick | View::Choices | View::Extra | View::Tray)
        );
        let touched = self.touched.as_ref().map(|(spot, ..)| *spot);
        for screen in self.bars.open.iter().map(|(screen, _)| *screen).collect::<Vec<_>>() {
            for bar in self.shell.bars_on(screen).iter().filter(|bar| bar.hides != NEVER) {
                let spot = Spot { view: View::Bar, screen, edge: bar.edge };
                let is_at = [self.pointed, touched, self.reach.bar].contains(&Some(spot));
                let is_used = in_use
                    && self.used.is_none_or(|used| used == screen)
                    && self.shell.is_bar_from(screen, bar.edge);
                let is_covered = bar.hides != COVERED || self.is_covered(screen, bar.edge);
                let tuck = !is_at && !is_used && is_covered;
                let key = (screen, bar.edge);
                if tuck == self.bars.tucked.contains(&key) {
                    continue;
                }
                self.bars.tucked.retain(|known| *known != key);
                if tuck {
                    self.bars.tucked.push(key);
                }
                let away = self.shell.margins_of_bar(screen, bar, tuck);
                if let Some(pane) = self.panes.iter_mut().find(|pane| pane.spot == spot) {
                    set_away(&pane.layer, away);
                    pane.say();
                }
            }
        }
    }

    /// Where a point of the surface of a view is for what draws it.
    pub(super) fn in_view(&self, spot: Option<Spot>, at: Vec2) -> Vec2 {
        let pane = self.panes.iter().find(|pane| Some(pane.spot) == spot);
        at / pane.map_or(1.0, |pane| pane.zoom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_bars_come_beside_the_old_ones_where_nothing_overlaps() {
        use Edge::*;
        assert!(can_follow(&[Bottom], &[Top]) && can_follow(&[Bottom], &[Left]));
        assert!(can_follow(&[Bottom, Top], &[Left, Right]));
        assert!(!can_follow(&[Bottom], &[Bottom, Top]));
        assert!(!can_follow(&[Bottom], &[Left, Top]));
        assert!(!can_follow(&[Bottom], &[]));
    }
}
