//! What stands among the programs on a bar: those that are always there, and the windows.

use plumora_look::surface::{Window, WindowId};

/// One button: a program with its windows, a single window of it, or a program that has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The number of its program among those that are always there.
    pub chosen: Option<usize>,
    /// The name of its program as its windows say it. Empty without a window.
    pub program: String,
    pub windows: Vec<WindowId>,
}

/// `of` says to which of the `chosen` programs a window belongs. Windows stand beside their program, and the others
/// follow in the order in which they came.
pub fn entries(windows: &[Window], chosen: usize, of: impl Fn(&Window) -> Option<usize>, joined: bool) -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    for number in 0..chosen {
        let own: Vec<&Window> = windows.iter().filter(|window| of(window) == Some(number)).collect();
        let program = own.first().map(|window| window.program.clone()).unwrap_or_default();
        if joined || own.is_empty() {
            let windows = own.iter().map(|window| window.id).collect();
            all.push(Entry { chosen: Some(number), program, windows });
        } else {
            let one = |window: &&Window| Entry {
                chosen: Some(number),
                program: window.program.clone(),
                windows: vec![window.id],
            };
            all.extend(own.iter().map(one));
        }
    }
    for window in windows.iter().filter(|window| of(window).is_none()) {
        // A window without the name of a program belongs to nothing.
        let same = |entry: &&mut Entry| {
            joined && entry.chosen.is_none() && !window.program.is_empty() && entry.program == window.program
        };
        match all.iter_mut().find(same) {
            Some(entry) => entry.windows.push(window.id),
            None => all.push(Entry { chosen: None, program: window.program.clone(), windows: vec![window.id] }),
        }
    }
    all
}

/// Leaves only `most` of them, but always that with the window that is used.
pub fn fit(entries: &mut Vec<Entry>, most: usize, used: Option<WindowId>) {
    let most = most.max(1);
    let has = |entry: &Entry| used.is_some_and(|used| entry.windows.contains(&used));
    if let Some(place) = entries.iter().skip(most).position(has) {
        entries.swap(most - 1, most + place);
    }
    entries.truncate(most);
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::{Window, WindowId};

    use super::{Entry, entries, fit};

    fn windows(programs: &[&str]) -> Vec<Window> {
        let one = |(number, program): (u32, &&str)| Window {
            id: WindowId(number),
            program: program.to_string(),
            ..Window::default()
        };
        (1..).zip(programs).map(one).collect()
    }

    /// Each entry as its program and how many windows it has.
    fn told(all: &[Entry]) -> Vec<(Option<usize>, usize)> {
        all.iter().map(|entry| (entry.chosen, entry.windows.len())).collect()
    }

    #[test]
    fn windows_stand_beside_their_program() {
        let windows = windows(&["mail", "files", "mail", "files", "", ""]);
        let of = |window: &Window| ["terminal", "files"].iter().position(|name| *name == window.program);
        let apart = entries(&windows, 2, of, false);
        let other = (None, 1);
        assert_eq!(told(&apart), [(Some(0), 0), (Some(1), 1), (Some(1), 1), other, other, other, other]);
        let joined = entries(&windows, 2, of, true);
        assert_eq!(told(&joined), [(Some(0), 0), (Some(1), 2), (None, 2), other, other]);
        assert_eq!(entries(&[], 0, of, true), []);
    }

    #[test]
    fn the_used_window_is_always_there() {
        let windows = windows(&["a", "b", "c", "d"]);
        let all = entries(&windows, 0, |_| None, false);
        let mut some = all.clone();
        fit(&mut some, 2, Some(windows[3].id));
        assert_eq!(some, [all[0].clone(), all[3].clone()]);
        some.clone_from(&all);
        fit(&mut some, 0, None);
        assert_eq!(some, all[..1]);
        fit(&mut some, 9, Some(windows[0].id));
        assert_eq!(some.len(), 1);
    }
}
