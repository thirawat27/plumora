//! Where the bars are, and where stands what opens beside them. Everything here is in the points of the screen.

use super::*;
use crate::bars::{Bar, COVERED, Edge, NEVER, Part};

/// So much of a bar that has gone away stays at the edge, where the pointer finds it.
const LEFT: f32 = 4.0;
/// Between the ends of a bar and its first and last part.
const PADDING: f32 = 8.0;

/// How much something takes from the four edges, or how far it stays away from them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Sides {
    pub fn at(&mut self, edge: Edge) -> &mut f32 {
        match edge {
            Edge::Bottom => &mut self.bottom,
            Edge::Top => &mut self.top,
            Edge::Left => &mut self.left,
            Edge::Right => &mut self.right,
        }
    }

    /// In the order that the compositor wants: from above, and then with the clock.
    pub fn whole(self) -> [i32; 4] {
        [self.top, self.right, self.bottom, self.left].map(|side| side.round() as i32)
    }
}

/// Where a view stands in the room that the bars leave: the edges to which it belongs, and how far it stays
/// away from them. Without two that are beside each other it is in the middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    pub edges: Vec<Edge>,
    pub away: Sides,
}

/// What is known about the bars beside the settings.
#[derive(Default)]
pub struct Bars {
    /// The edge of the one that is drawn or used now, on the screen `here`.
    pub now: Edge,
    /// The edge of the one beside which something has opened.
    pub(super) from: Edge,
    /// The screen on which something opens, and the sizes of all of them.
    pub used: u32,
    pub sizes: Vec<(u32, (u32, u32))>,
    /// Where the sound is on each of them, for the wheel.
    pub(super) sounds: HashMap<(u32, Edge), Rect>,
    /// The windows that "Show the desktop" has put away.
    pub(super) cleared: Vec<u32>,
    /// The program that is dragged on one of them, and the windows in the order that they were given that way.
    pub(super) carried: Option<carry::Carried>,
    pub(super) order: Vec<u32>,
}

impl Bars {
    pub(super) fn forget(&mut self, screen: u32) {
        self.sizes.retain(|(known, _)| *known != screen);
        self.sounds.retain(|(known, _), _| *known != screen);
    }
}

/// The room for the parts of a bar: they stand one after the other along it.
#[derive(Clone, Copy)]
pub(super) struct Rail {
    pub area: Rect,
    pub upright: bool,
}

impl Rail {
    /// The one of a bar that is there, without the space around its parts.
    pub fn of(bar: &Bar, place: Rect) -> Self {
        let upright = bar.edge.is_upright();
        let (x, y) = if upright { (6.0, 8.0) } else { (8.0, 6.0) };
        Self { area: Rect::from_min_max(place.min + vec2(x, y), place.max - vec2(x, y)), upright }
    }

    pub fn long(self) -> f32 {
        if self.upright { self.area.height() } else { self.area.width() }
    }
}

impl Bar {
    /// What the windows leave free for it: it and the space beside it.
    pub fn zone(&self) -> f32 {
        (BAR_ZONE * self.zoom()).round()
    }

    /// How high its view is, or how wide at the side.
    pub fn depth(&self) -> f32 {
        ((BAR_HEIGHT + 2.0 * MARGIN) * self.zoom()).round()
    }
}

impl Shell {
    /// The screen that counts as the first one: the one that the person has chosen for the icons, or the first
    /// that there is. Others look at the stage.
    pub fn main_screen(&self) -> Option<u32> {
        let mut screens = self.outputs.iter().filter(|output| Some(output.number) != self.stage);
        let wanted = &self.style.icon_screen;
        let chosen = screens.clone().find(|output| !wanted.is_empty() && output.name == *wanted);
        chosen.or_else(|| screens.next()).map(|output| output.number)
    }

    /// The bars of a screen, in the order in which they take their room. There is always one somewhere, or
    /// nobody would find the way back.
    pub fn bars_on(&self, screen: u32) -> Vec<Bar> {
        if self.stage == Some(screen) {
            return Vec::new();
        }
        let main = self.main_screen();
        let of = |output: &Output| self.style.bars_of(&output.name, Some(output.number) == main);
        let Some(output) = self.outputs.iter().find(|output| output.number == screen) else {
            return self.style.bars();
        };
        let bars = of(output);
        let others = || self.outputs.iter().filter(|output| Some(output.number) != self.stage);
        if bars.is_empty() && main == Some(screen) && others().all(|output| of(output).is_empty()) {
            return self.style.bars();
        }
        bars
    }

    /// The bar that is drawn or used now. One that has just gone is drawn as the first one.
    pub(super) fn bar_now(&self) -> Bar {
        let mut bars = self.bars_on(self.here);
        let place = bars.iter().position(|bar| bar.edge == self.bars.now).unwrap_or(0);
        if bars.is_empty() { Bar::default() } else { bars.swap_remove(place) }
    }

    /// Which one that is among all bars.
    pub(super) fn bar_here(&self) -> (u32, Edge) {
        (self.here, self.bars.now)
    }

    /// Somebody uses this bar: what opens now stands beside it.
    pub fn use_bar(&mut self, edge: Edge) {
        (self.bars.now, self.bars.from) = (edge, edge);
    }

    /// A key opens something. It stands beside the bar that has it, or else beside the first one.
    pub fn use_bar_with(&mut self, part: Part) {
        let bars = self.bars_on(self.bars.used);
        let bar = bars.iter().find(|bar| bar.parts.has(part)).or(bars.first());
        self.bars.from = bar.map_or(self.bars.from, |bar| bar.edge);
        if let Some(edge) = bar.map(|bar| bar.edge) {
            self.bars.now = edge;
        }
    }

    /// What the bars of a screen take from it. Those that go away take nothing.
    pub fn taken(&self, screen: u32) -> Sides {
        let mut taken = Sides::default();
        for bar in self.bars_on(screen).iter().filter(|bar| bar.hides == NEVER) {
            *taken.at(bar.edge) = bar.zone();
        }
        taken
    }

    /// What the icons and the things leave free beside that: the place of the bars that only go away while
    /// a window covers them.
    pub fn away_on_desk(&self, screen: u32) -> Sides {
        let mut away = Sides::default();
        for bar in self.bars_on(screen).iter().filter(|bar| bar.hides == COVERED) {
            *away.at(bar.edge) = bar.zone();
        }
        away
    }

    /// The bar beside which something has opened, on this screen.
    fn bar_from(&self, screen: u32) -> Option<Bar> {
        let bars = self.bars_on(screen);
        bars.iter().find(|bar| bar.edge == self.bars.from).or(bars.first()).cloned()
    }

    /// The same as `taken`, with the bar beside which something opens, also if it goes away.
    pub(super) fn taken_beside(&self, screen: u32) -> Sides {
        let mut taken = self.taken(screen);
        if let Some(bar) = self.bar_from(screen) {
            *taken.at(bar.edge) = bar.zone();
        }
        taken
    }

    /// What the bars leave of the screen that is used, for what opens there.
    pub(super) fn room(&self) -> Vec2 {
        let taken = self.taken_beside(self.bars.used);
        vec2(
            (self.screen.0 as f32 - taken.left - taken.right).max(0.0),
            (self.screen.1 as f32 - taken.top - taken.bottom).max(0.0),
        )
    }

    pub(super) fn size_of(&self, screen: u32) -> Vec2 {
        let known = self.bars.sizes.iter().find(|(number, _)| *number == screen);
        let (width, height) = known.map_or(self.screen, |(_, size)| *size);
        vec2(width as f32, height as f32)
    }

    /// How far a bar stays away from the edges: those of its long sides belong to bars that came first, and also
    /// go away. The compositor knows the others. One that is `tucked` lies beyond its own edge.
    pub fn margins_of_bar(&self, screen: u32, bar: &Bar, tucked: bool) -> Sides {
        let mut away = Sides::default();
        if bar.hides != NEVER {
            for other in self.bars_on(screen).iter().take_while(|other| other.edge != bar.edge) {
                if other.hides != NEVER && other.edge.is_upright() != bar.edge.is_upright() {
                    *away.at(other.edge) = other.zone();
                }
            }
            if tucked {
                *away.at(bar.edge) = LEFT - bar.depth();
            }
        }
        away
    }

    /// What other bars take from a bar at both of its ends.
    fn beside_bar(&self, screen: u32, bar: &Bar) -> Sides {
        let mut before = self.margins_of_bar(screen, bar, false);
        let all = self.bars_on(screen);
        let is_later = |other: &Bar| {
            bar.hides != NEVER
                || all.iter().take_while(|known| known.edge != bar.edge).any(|known| known == other)
        };
        for other in all.iter().filter(|other| other.hides == NEVER && is_later(other)) {
            *before.at(other.edge) = other.zone();
        }
        before
    }

    /// Where the view of a bar begins, along it.
    fn start_of_bar(&self, screen: u32, bar: &Bar) -> f32 {
        let before = self.beside_bar(screen, bar);
        if bar.edge.is_upright() { before.top } else { before.left }
    }

    /// Where the view of a bar is on its screen.
    pub(super) fn place_of_bar(&self, screen: u32, bar: &Bar) -> Rect {
        let (all, beside, depth) = (self.size_of(screen), self.beside_bar(screen, bar), bar.depth());
        let (wide, high) = (all.x - beside.left - beside.right, all.y - beside.top - beside.bottom);
        match bar.edge {
            Edge::Bottom => rect(beside.left, all.y - depth, wide, depth),
            Edge::Top => rect(beside.left, 0.0, wide, depth),
            Edge::Left => rect(0.0, beside.top, depth, high),
            Edge::Right => rect(all.x - depth, beside.top, depth, high),
        }
    }

    /// The room for what stands on the desktop, on a screen of this size: what all bars leave that do not go away
    /// from there.
    pub fn room_on_desk(&self, screen: u32, size: Vec2) -> Vec2 {
        let (taken, away) = (self.taken(screen), self.away_on_desk(screen));
        vec2(
            (size.x - taken.left - taken.right - away.left - away.right).max(0.0),
            (size.y - taken.top - taken.bottom - away.top - away.bottom).max(0.0),
        )
    }

    /// Where that room begins.
    pub fn corner_of_desk(&self, screen: u32) -> Vec2 {
        let (taken, away) = (self.taken(screen), self.away_on_desk(screen));
        vec2(taken.left + away.left, taken.top + away.top)
    }

    /// Something that stands so far from the corner of that room.
    fn on_desk(&self, screen: u32, (left, top): (f32, f32)) -> Stand {
        let away = self.away_on_desk(screen);
        let away = Sides { left: left + away.left, top: top + away.top, ..Sides::default() };
        Stand { edges: vec![Edge::Top, Edge::Left], away }
    }

    /// The place of a part that is so far from the start of the bar, and so long. It is mirrored for languages
    /// that are read from the right.
    pub(super) fn on_rail(&self, Rail { area, upright }: Rail, start: f32, long: f32) -> Rect {
        if upright {
            return rect(area.min.x, area.min.y + start, area.width(), long);
        }
        self.turn(area, rect(area.min.x + start, area.min.y, long, BUTTON))
    }

    /// How far along the screen a point of the view of the bar is.
    pub(super) fn along_bar(&self, at: Vec2) -> f32 {
        let bar = self.bar_now();
        let way = if bar.edge.is_upright() { at.y } else { at.x };
        self.start_of_bar(self.here, &bar) + way * bar.zoom()
    }

    /// Where on the screen the middle of something on the bar is that is drawn now, along the bar.
    pub(super) fn middle_on_bar(&self, area: Rect, place: Rect) -> f32 {
        let bar = self.bar_now();
        let way = place.center() - area.min;
        let way = if bar.edge.is_upright() { way.y } else { way.x };
        self.start_of_bar(self.here, &bar) + (MARGIN + PADDING + way) * bar.zoom()
    }

    /// Where the pictures of windows and what signs say stand: beside a place on a bar with this edge.
    fn beside(&self, screen: u32, edge: Edge, middle: f32, size: Vec2) -> Stand {
        let taken = self.taken(screen);
        let all = self.size_of(screen);
        let mut away = Sides::default();
        if let Some(bar) = self.bars_on(screen).iter().find(|bar| bar.edge == edge && bar.hides != NEVER) {
            *away.at(edge) = bar.zone();
        }
        let fit = |size: f32, before: f32, room: f32| {
            (middle - before - size / 2.0).clamp(0.0, (room - size).max(0.0))
        };
        let other = if edge.is_upright() {
            away.top = fit(size.y, taken.top, all.y - taken.top - taken.bottom - self.board_height());
            Edge::Top
        } else {
            away.left = fit(size.x, taken.left, all.x - taken.left - taken.right);
            Edge::Left
        };
        Stand { edges: vec![edge, other], away }
    }

    /// Where a view of the desktop stands on a screen.
    pub fn stand(&self, view: View, screen: u32) -> Stand {
        let (width, height) = self.size(view);
        let size = vec2(width as f32, height as f32);
        let from = self.bar_from(screen);
        let edge = from.as_ref().map_or(self.bars.from, |bar| bar.edge);
        match view {
            View::Choices => match self.choices_at() {
                // What the desktop offers stands where the pointer is.
                Some(at) => self.on_desk(screen, at),
                None => self.beside(screen, edge, self.middle_of_choices(), size),
            },
            View::Extra => match self.popup_at() {
                Some(at) => self.on_desk(screen, at),
                None => self.beside(screen, edge, self.extras.at.x, size),
            },
            View::Clock | View::Thing(_) => {
                let id = if let View::Thing(id) = view { id } else { crate::things::CLOCK };
                let corner = self.thing_corner(id, screen);
                self.on_desk(screen, (corner.x, corner.y))
            }
            View::Tray => self.beside(screen, edge, self.middle_of_tray(), size),
            View::Peek | View::Tip => {
                let known = if view == View::Peek { self.peek_at() } else { self.tip_at() };
                let (edge, middle) = known.unwrap_or((edge, 0.0));
                self.beside(screen, edge, middle, size)
            }
            // The menu stands at the end of the bar at which its button is, and the panel at that of the clock.
            View::Start | View::Quick => {
                let part = if view == View::Start { Part::Start } else { Part::Clock };
                let usual = if view == View::Start { 0 } else { 2 };
                let parts = from.map(|bar| bar.parts);
                let place = parts.as_ref().and_then(|parts| {
                    parts.place_of(part).or(parts.place_of(Part::Signs).filter(|_| view == View::Quick))
                });
                let group = place.map_or(usual, |(group, _)| group);
                let all = self.size_of(screen);
                let mut stand =
                    self.beside(screen, edge, if edge.is_upright() { all.y } else { all.x } / 2.0, size);
                let is_first = (group == 0) != (self.language.starts_right() && !edge.is_upright());
                if group != 1 {
                    let ends =
                        if edge.is_upright() { [Edge::Top, Edge::Bottom] } else { [Edge::Left, Edge::Right] };
                    *stand.away.at(ends[0]) = 0.0;
                    stand.edges[1] = ends[usize::from(!is_first)];
                }
                stand
            }
            View::Clicks => {
                let (at_right, at_top) = self.clicks_side();
                self.in_corner(screen, at_right, at_top)
            }
            View::Popups => {
                let (is_above, is_right) = self.popups.corner();
                self.in_corner(screen, is_right, is_above)
            }
            View::Level | View::Board => Stand { edges: vec![Edge::Bottom], ..Stand::default() },
            _ => Stand::default(),
        }
    }

    /// In a corner, and not where a bar comes that has gone away.
    fn in_corner(&self, screen: u32, at_right: bool, at_top: bool) -> Stand {
        let edges = vec![
            if at_top { Edge::Top } else { Edge::Bottom },
            if at_right { Edge::Right } else { Edge::Left },
        ];
        let mut away = Sides::default();
        for bar in self.bars_on(screen).iter().filter(|bar| bar.hides != NEVER && edges.contains(&bar.edge)) {
            *away.at(bar.edge) = bar.zone();
        }
        Stand { edges, away }
    }

    /// Where the upper left corner of a view of this size is on its screen.
    pub(super) fn corner_of(&self, view: View, size: Vec2, screen: u32) -> Vec2 {
        let all = self.size_of(screen);
        if view == View::Bar {
            let bar = self.bar_now();
            let start = self.start_of_bar(screen, &bar);
            return match bar.edge {
                Edge::Bottom => vec2(start, all.y - size.y),
                Edge::Top => vec2(start, 0.0),
                Edge::Left => vec2(0.0, start),
                Edge::Right => vec2(all.x - size.x, start),
            };
        }
        if view == View::Overview {
            return Vec2::ZERO;
        }
        let mut taken = self.taken(screen);
        // The keyboard on the screen stands at the bottom, and all others make room for it.
        if view != View::Board {
            taken.bottom += self.board_height();
        }
        let Stand { edges, away } = self.stand(view, screen);
        let along = |(first, last): (Edge, Edge), (before, after): (f32, f32), (all, size): (f32, f32)| {
            let mut away = away;
            match (edges.contains(&first), edges.contains(&last)) {
                (true, _) => before + *away.at(first),
                (_, true) => all - after - *away.at(last) - size,
                _ => (before + all - after - size) / 2.0,
            }
        };
        vec2(
            along((Edge::Left, Edge::Right), (taken.left, taken.right), (all.x, size.x)),
            along((Edge::Top, Edge::Bottom), (taken.top, taken.bottom), (all.y, size.y)),
        )
    }

    /// Whether that is open and belongs to the bar that is drawn now, whose button is lit then.
    pub fn is_open_here(&self, view: View) -> bool {
        self.open == Some(view) && self.is_bar_from(self.bars.used, self.bars.now)
    }

    /// Whether something has opened beside this bar, or would.
    pub fn is_bar_from(&self, screen: u32, edge: Edge) -> bool {
        self.bar_from(screen).is_some_and(|bar| bar.edge == edge)
    }
}
