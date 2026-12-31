//! Workspaces that come and go by themselves: behind the last one with a window there is always an empty one, and every
//! other empty one goes when nobody looks at it.

use plumora_look::Desktop;
use plumora_look::settings::{MOST_SPACES, OWN_SPACES, SPACE_NAMES};
use plumora_look::surface::{Screen, ScreenId, Space, SpaceId, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Add(ScreenId),
    Remove(SpaceId),
}

#[derive(Debug, Default)]
pub struct Spare {
    /// The workspaces when something was asked for last. The answer comes with other ones.
    asked: Vec<Space>,
}

impl Spare {
    pub fn follow(&mut self, desktop: &mut Desktop) {
        if !desktop.settings.get(&OWN_SPACES) || desktop.spaces == self.asked {
            return;
        }
        self.asked.clear();
        let named = desktop.settings.get(&SPACE_NAMES).iter().map(|(number, _)| *number).max().unwrap_or_default();
        let wanted = desktop.screens.iter().find_map(|screen| change(screen, &desktop.spaces, &desktop.windows, named));
        match wanted {
            Some(Change::Add(screen)) => desktop.add_space(screen),
            Some(Change::Remove(space)) => desktop.remove_space(space),
            None => return,
        }
        self.asked.clone_from(&desktop.spaces);
    }
}

/// One thing after the other, since the numbers of the rest change with it. Those up to `named` stay, as somebody has given
/// them names.
fn change(screen: &Screen, spaces: &[Space], windows: &[Window], named: u32) -> Option<Change> {
    let here = || spaces.iter().filter(|space| space.screen == screen.id);
    let is_on = |window: &Window, space: &Space| window.screen == screen.name && window.space == space.number;
    let is_used = |space: &Space| {
        let has_window = windows.iter().any(|window| !window.everywhere && !window.aside && is_on(window, space));
        has_window || space.number <= named
    };
    let last = here().max_by_key(|space| space.number)?;
    if is_used(last) {
        return (last.number < MOST_SPACES).then_some(Change::Add(screen.id));
    }
    let is_over = |space: &&Space| space.id != last.id && !space.active && !is_used(space);
    if let Some(over) = here().filter(is_over).max_by_key(|space| space.number) {
        return Some(Change::Remove(over.id));
    }
    // Somebody looks at the one before it, which is as empty.
    let before = here().find(|space| space.number + 1 == last.number)?;
    (!last.active && !is_used(before)).then_some(Change::Remove(last.id))
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::{Screen, ScreenId, Space, SpaceId, Window};

    use super::{Change, change};

    /// With so many workspaces, of which this one is seen, and windows on these.
    fn of(count: u32, active: u32, used: &[u32], named: u32) -> Option<Change> {
        let screen = Screen { id: ScreenId::default(), name: "DP-1".into(), size: None };
        let space = |number| Space {
            id: SpaceId(number),
            screen: screen.id,
            number,
            name: number.to_string(),
            active: number == active,
            calls: false,
        };
        let window = |space: &u32| Window { screen: "DP-1".into(), space: *space, ..Window::default() };
        let spaces: Vec<_> = (1..=count).map(space).collect();
        change(&screen, &spaces, &used.iter().map(window).collect::<Vec<_>>(), named)
    }

    #[test]
    fn there_is_always_one_empty_workspace_at_the_end() {
        let add = Some(Change::Add(ScreenId::default()));
        assert_eq!((of(1, 1, &[], 0), of(1, 1, &[1], 0), of(2, 1, &[1], 0)), (None, add, None));
        assert_eq!(of(32, 1, &[32], 0), None);
        // Those of the beginning go one after the other.
        assert_eq!(of(4, 1, &[1], 0), Some(Change::Remove(SpaceId(3))));
        assert_eq!(of(3, 1, &[], 0), Some(Change::Remove(SpaceId(2))));
        assert_eq!(of(2, 1, &[], 0), Some(Change::Remove(SpaceId(2))));
        assert_eq!(of(2, 2, &[], 0), Some(Change::Remove(SpaceId(1))));
    }

    #[test]
    fn an_empty_one_in_the_middle_goes_when_nobody_looks_at_it() {
        assert_eq!(of(4, 2, &[1, 3], 0), None);
        assert_eq!(of(4, 1, &[1, 3], 0), Some(Change::Remove(SpaceId(2))));
        assert_eq!(of(4, 1, &[1, 3], 2), None, "it has a name");
        assert_eq!(of(2, 1, &[], 2), Some(Change::Add(ScreenId::default())));
    }
}
