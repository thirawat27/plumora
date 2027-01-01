//! Brings the programs of a set to their workspaces. Some of them have a window already, and others get one in a while.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use plumora_look::Desktop;
use plumora_look::surface::{ScreenId, Window, WindowId, Wish};

/// A program that takes longer has its window wherever somebody is by then.
const PATIENCE: Duration = Duration::from_secs(30);

pub struct Placing {
    /// The workspaces of the programs by their ids.
    spaces: Vec<(String, u32)>,
    /// Those that have no window yet.
    waits: Vec<String>,
    /// The workspace that is to be seen, until it is.
    goal: Option<(Option<ScreenId>, u32)>,
    /// Until the window manager has told of them.
    made: HashMap<ScreenId, u32>,
    until: Instant,
}

/// Which windows go where. One of a program that is there already is enough.
fn moves(spaces: &[(String, u32)], windows: &[(String, &Window)]) -> Vec<(WindowId, u32)> {
    let mut all = Vec::new();
    for (id, space) in spaces {
        let own =
            || windows.iter().filter(|(program, window)| program == id && !window.aside).map(|(_, window)| *window);
        if !own().any(|window| window.space == *space || window.everywhere) {
            all.extend(own().map(|window| (window.id, *space)));
        }
    }
    all
}

impl Placing {
    /// Moves those that are there. `started` are on their way.
    pub fn new(
        spaces: Vec<(String, u32)>,
        started: Vec<String>,
        screen: Option<ScreenId>,
        desktop: &mut Desktop,
    ) -> Self {
        let goal = spaces.first().map(|(_, space)| (screen, *space));
        let mut own = Self { spaces, waits: started, goal, made: HashMap::new(), until: Instant::now() + PATIENCE };
        let windows = own.known(desktop);
        let windows: Vec<(String, &Window)> = windows.iter().map(|(id, window)| (id.clone(), window)).collect();
        for (window, space) in moves(&own.spaces, &windows) {
            own.put(window, space, desktop);
        }
        own
    }

    fn known(&self, desktop: &Desktop) -> Vec<(String, Window)> {
        let known = |window: &Window| Some((desktop.programs.of_window(&window.program)?.id.clone(), window.clone()));
        desktop.windows.iter().filter_map(known).collect()
    }

    pub fn until(&self) -> Instant {
        self.until
    }

    pub fn is_over(&self, now: Instant) -> bool {
        self.waits.is_empty() && self.goal.is_none() || now >= self.until
    }

    /// Something has changed: perhaps a window has come.
    pub fn go_on(&mut self, desktop: &mut Desktop) {
        if Instant::now() >= self.until {
            return;
        }
        self.look(desktop);
        for (id, window) in self.known(desktop) {
            // Its screen comes a moment after it.
            if window.screen.is_empty() || !self.waits.contains(&id) {
                continue;
            }
            self.waits.retain(|waits| *waits != id);
            let space = self.spaces.iter().find(|(known, _)| *known == id).map(|(_, space)| *space);
            if let Some(space) = space.filter(|space| *space != window.space) {
                self.put(window.id, space, desktop);
            }
        }
    }

    /// Goes to the workspace of the first program, as soon as it is there.
    fn look(&mut self, desktop: &mut Desktop) {
        let Some((screen, number)) = self.goal else { return };
        let screen = screen.or(desktop.screens.first().map(|screen| screen.id));
        let Some(screen) = screen else { return };
        match desktop.spaces.iter().find(|space| space.screen == screen && space.number == number) {
            Some(space) => {
                if !space.active {
                    desktop.go_to(space.id);
                }
                self.goal = None;
            }
            None => self.make(screen, number, desktop),
        }
    }

    fn put(&mut self, window: WindowId, space: u32, desktop: &mut Desktop) {
        let screen = desktop.windows.iter().find(|it| it.id == window).map(|window| &window.screen);
        let screen = desktop.screens.iter().find(|it| Some(&it.name) == screen).map(|screen| screen.id);
        if let Some(screen) = screen.or(desktop.screens.first().map(|screen| screen.id)) {
            self.make(screen, space, desktop);
        }
        desktop.wish(window, Wish::ToSpace(space));
    }

    fn make(&mut self, screen: ScreenId, most: u32, desktop: &mut Desktop) {
        let made = self.made.get(&screen).copied().unwrap_or_default();
        self.made.insert(screen, make_spaces(screen, most, made, desktop));
    }
}

/// Adds workspaces to this screen until it has so many, and says how many it has then. `made` are those of which the
/// window manager has perhaps not told yet.
pub fn make_spaces(screen: ScreenId, most: u32, made: u32, desktop: &mut Desktop) -> u32 {
    let count = made.max(desktop.spaces.iter().filter(|space| space.screen == screen).count() as u32);
    (count..most).for_each(|_| desktop.add_space(screen));
    count.max(most)
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::{Window, WindowId};

    use super::moves;

    #[test]
    fn a_program_that_is_there_already_stays() {
        let window = |id, space| Window { id: WindowId(id), space, ..Window::default() };
        let (one, two, three) = (window(1, 1), window(2, 2), window(3, 1));
        let windows = [("a".to_string(), &one), ("a".into(), &two), ("b".into(), &three)];
        let spaces = [("a".to_string(), 2), ("b".into(), 3), ("c".into(), 1)];
        assert_eq!(moves(&spaces, &windows), [(WindowId(3), 3)]);
        let aside = Window { aside: true, ..three.clone() };
        assert_eq!(moves(&spaces, &[("b".into(), &aside)]), []);
    }
}
