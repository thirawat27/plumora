//! What the overview shows on a screen, where all of it is, and where a window can be let go.

use alovira::{ImageId, Rect, Vec2, rect, vec2};
use plumora_look::Desktop;
use plumora_look::surface::{Screen, ScreenId, Space, SpaceId, Window, WindowId};

use super::plan::{Plan, plan};
use super::shelf::HIGH;

/// More of them the window manager does not make.
const MOST: usize = 32;
/// Between the edges of the screen and everything, and between two windows.
const AROUND: f32 = 28.0;
const BETWEEN: f32 = 20.0;
/// Between two workspaces. A window can be let go there.
pub const GAP: f32 = 20.0;
/// Of a workspace: the line with its name.
pub const LINE: f32 = 24.0;
/// The last card, which makes one more.
const ADD: f32 = 52.0;
/// Of a window: the line with its title, and the room around its picture.
pub const HEAD: f32 = 34.0;
pub const INNER: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub window: WindowId,
    pub screen: ScreenId,
    /// Where the pointer went down, from the corner of the window as it is shown.
    pub hold: Vec2,
    pub from: Vec2,
    pub at: Vec2,
    /// Before that it may be a click.
    pub is_far: bool,
}

/// Where a window can be let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Space(u32),
    /// Before the workspace with this number, or behind the last one.
    Between(u32),
    Screen(ScreenId),
}

/// What somebody wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Close,
    Use(WindowId),
    End(WindowId),
    /// The button went down on a window.
    Take(Pull),
    Go(SpaceId),
    Add,
    Remove(SpaceId),
}

/// What is on a screen now.
pub struct Seen {
    pub screen: ScreenId,
    pub name: String,
    pub spaces: Vec<Space>,
    /// Of the workspace that is seen.
    pub windows: Vec<Window>,
    /// The windows of all workspaces, one after the other.
    pub all: Vec<Vec<Window>>,
    pub others: Vec<Screen>,
    /// The wallpaper, for the ground of the small workspaces.
    pub paper: Option<ImageId>,
}

impl Seen {
    pub fn new(screen: ScreenId, desktop: &Desktop) -> Self {
        let own = desktop.screens.iter().find(|it| it.id == screen);
        let name = own.map(|own| own.name.clone()).unwrap_or_default();
        let spaces: Vec<Space> = desktop.spaces.iter().filter(|space| space.screen == screen).cloned().collect();
        let of = |number: u32| -> Vec<Window> {
            let is_there = |window: &&Window| {
                window.screen == name && !window.aside && (window.everywhere || window.space == number)
            };
            desktop.windows.iter().filter(is_there).cloned().collect()
        };
        let all: Vec<_> = spaces.iter().map(|space| of(space.number)).collect();
        let active = spaces.iter().position(|space| space.active);
        let windows = active.and_then(|active| all.get(active)).cloned().unwrap_or_default();
        let others = desktop.screens.iter().filter(|it| it.id != screen).cloned().collect();
        Self { screen, name, spaces, windows, all, others, paper: None }
    }

    /// Whether there can be one more workspace.
    pub fn can_add(&self) -> bool {
        (1..MOST).contains(&self.spaces.len())
    }
}

/// Where everything is.
pub struct Sheet {
    pub all: Rect,
    /// As people read them.
    pub spaces: Vec<Rect>,
    pub add: Option<Rect>,
    pub others: Vec<Rect>,
    pub room: Rect,
    /// For the sets of programs.
    pub shelf: Option<Rect>,
    plan: Plan,
    pub is_mirrored: bool,
}

impl Sheet {
    pub fn new(all: Rect, seen: &Seen, has_shelf: bool, is_mirrored: bool) -> Self {
        let high = (all.height() * 0.17).clamp(84.0, 150.0);
        let count = seen.spaces.len();
        let add = if seen.can_add() { ADD + GAP } else { 0.0 };
        let cards = (count + seen.others.len()) as f32;
        let shape = all.width() / all.height().max(1.0);
        let free = all.width() - 2.0 * AROUND - add + GAP;
        let wide = ((high - LINE) * shape).min(free / cards.max(1.0) - GAP).max(24.0).floor();
        let long = cards * (wide + GAP) + add - GAP;
        let mut left = (all.center().x - long / 2.0).round();
        let mut next = |wide: f32| {
            let start = left;
            left += wide + GAP;
            let start = if is_mirrored { all.min.x + all.max.x - start - wide } else { start };
            rect(start, all.min.y + AROUND * 0.7, wide, high.round())
        };
        let spaces: Vec<Rect> = seen.spaces.iter().map(|_| next(wide)).collect();
        let add = seen.can_add().then(|| next(ADD));
        let others: Vec<Rect> = seen.others.iter().map(|_| next(wide)).collect();
        let top = all.min.y + AROUND * 1.7 + high;
        let wide = all.width() - 2.0 * AROUND;
        let shelf = has_shelf.then(|| rect(all.min.x + AROUND, all.max.y - AROUND * 0.7 - HIGH, wide, HIGH));
        let end = shelf.map_or(all.max.y - AROUND, |shelf| shelf.min.y - GAP);
        let room = rect(all.min.x + AROUND, top, wide, (end - top).max(1.0));
        let fixed = HEAD + INNER;
        let plan = plan(room.size(), seen.windows.len().max(1), (vec2(560.0, 340.0 + fixed), fixed), BETWEEN);
        Self { all, spaces, add, others, room, shelf, plan, is_mirrored }
    }

    pub fn columns(&self) -> usize {
        self.plan.columns
    }

    pub fn window(&self, seen: &Seen, number: usize) -> Rect {
        self.plan.place(self.room, seen.windows.len(), BETWEEN, number, self.is_mirrored)
    }

    /// The room before the workspace with this number, or behind the last one.
    pub fn between(&self, number: u32) -> Option<Rect> {
        let place = number as usize - 1;
        let (card, is_before) = match self.spaces.get(place) {
            Some(card) => (card, true),
            None => (self.spaces.last()?, false),
        };
        let left = if is_before != self.is_mirrored { card.min.x - GAP } else { card.max.x };
        Some(rect(left, card.min.y, GAP, card.height()))
    }

    pub fn goal(&self, at: Vec2, seen: &Seen) -> Option<Goal> {
        let is_there = |place: &Rect| place.contains(at);
        if let Some(place) = self.spaces.iter().position(is_there) {
            return Some(Goal::Space(place as u32 + 1));
        }
        if let Some(place) = self.others.iter().position(is_there) {
            return Some(Goal::Screen(seen.others[place].id));
        }
        let last = seen.spaces.len() as u32 + 1;
        if self.add.is_some_and(|add| add.contains(at)) {
            return Some(Goal::Between(last));
        }
        (1..=last)
            .filter(|_| self.add.is_some())
            .find(|n| self.between(*n).as_ref().is_some_and(is_there))
            .map(Goal::Between)
    }
}

/// Where the window is that goes with the pointer. It gets smaller, so that one sees where it goes.
pub fn pulled(pull: &Pull, size: Vec2) -> Rect {
    const LONGEST: f32 = 200.0;
    let less = (LONGEST / size.x.max(1.0)).min(1.0);
    Rect::from_min_size(pull.at - pull.hold * less, vec2(size.x, size.y) * less)
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};
    use plumora_look::surface::{Screen, ScreenId, Space, SpaceId, Window, WindowId};

    use super::{Goal, Seen, Sheet};

    fn seen(spaces: u32, windows: u32, others: usize) -> Seen {
        let space = |number| Space {
            id: SpaceId(number),
            screen: ScreenId::default(),
            number,
            name: String::new(),
            active: number == 1,
            calls: false,
        };
        let window = |id| Window { id: WindowId(id), space: 1, ..Window::default() };
        let windows: Vec<Window> = (0..windows).map(window).collect();
        let other = Screen { id: ScreenId::default(), name: "DP-2".into(), size: None };
        Seen {
            screen: ScreenId::default(),
            name: "DP-1".into(),
            spaces: (1..=spaces).map(space).collect(),
            all: vec![windows.clone(); spaces as usize],
            windows,
            others: vec![other; others],
            paper: None,
        }
    }

    #[test]
    fn everything_is_on_the_screen() {
        for (wide, high) in [(800.0, 480.0), (1024.0, 600.0), (3840.0, 2160.0), (1080.0, 1920.0)] {
            for (spaces, windows, others) in [(1, 0, 0), (4, 3, 1), (12, 30, 2)] {
                let (all, seen) = (rect(0.0, 0.0, wide, high), seen(spaces, windows, others));
                let sheet = Sheet::new(all, &seen, true, false);
                let windows = (0..seen.windows.len()).map(|number| sheet.window(&seen, number));
                for place in sheet
                    .spaces
                    .iter()
                    .chain(&sheet.others)
                    .chain(&sheet.add)
                    .chain(&sheet.shelf)
                    .copied()
                    .chain(windows)
                {
                    assert!(place.min.x >= 0.0 && place.max.x <= wide, "{wide} {spaces}: {place:?}");
                    assert!(place.min.y >= 0.0 && place.max.y <= high, "{high} {spaces}: {place:?}");
                }
            }
        }
    }

    #[test]
    fn a_window_can_be_let_go_between_two_workspaces() {
        for is_mirrored in [false, true] {
            let seen = seen(3, 1, 1);
            let sheet = Sheet::new(rect(0.0, 0.0, 1366.0, 768.0), &seen, false, is_mirrored);
            let goal = |at| sheet.goal(at, &seen);
            let (first, second) = (sheet.spaces[0], sheet.spaces[1]);
            assert_eq!(goal(second.center()), Some(Goal::Space(2)));
            assert_eq!(goal((first.center() + second.center()) * 0.5), Some(Goal::Between(2)));
            let away = vec2((first.width() + 10.0) / 2.0, 0.0) * if is_mirrored { 1.0 } else { -1.0 };
            assert_eq!(goal(first.center() + away), Some(Goal::Between(1)));
            assert_eq!(goal(sheet.add.unwrap().center()), Some(Goal::Between(4)));
            assert_eq!(goal(sheet.others[0].center()), Some(Goal::Screen(ScreenId::default())));
            assert_eq!(goal(vec2(600.0, 500.0)), None);
        }
    }
}
