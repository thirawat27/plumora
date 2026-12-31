//! What stands among the programs on a bar: those that are always there, and the windows.

use plumora_look::surface::WindowId;

/// One button: a program with its windows, a single window of it, or a program that has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its id, or what its windows say if nobody knows it.
    pub program: String,
    /// Whether it is always there.
    pub is_chosen: bool,
    pub windows: Vec<WindowId>,
}

/// `windows` come with their programs. They stand beside those of the `chosen` ones, and the others follow in the order
/// in which they came.
pub fn entries(windows: &[(WindowId, String)], chosen: &[String], joined: bool) -> Vec<Entry> {
    let mut all: Vec<Entry> = Vec::new();
    for program in chosen {
        let own: Vec<WindowId> = windows.iter().filter(|(_, it)| it == program).map(|(window, _)| *window).collect();
        let entry = |windows| Entry { program: program.clone(), is_chosen: true, windows };
        if joined || own.is_empty() {
            all.push(entry(own));
        } else {
            all.extend(own.into_iter().map(|window| entry(vec![window])));
        }
    }
    for (window, program) in windows.iter().filter(|(_, program)| !chosen.contains(program)) {
        // A window without the name of a program belongs to nothing.
        let same = |entry: &&mut Entry| joined && !program.is_empty() && entry.program == *program;
        match all.iter_mut().find(same) {
            Some(entry) => entry.windows.push(*window),
            None => all.push(Entry { program: program.clone(), is_chosen: false, windows: vec![*window] }),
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
    use plumora_look::surface::WindowId;

    use super::{Entry, entries, fit};

    fn windows(programs: &[&str]) -> Vec<(WindowId, String)> {
        (1..).zip(programs).map(|(number, program)| (WindowId(number), program.to_string())).collect()
    }

    /// Each entry as its program and how many windows it has.
    fn told(all: &[Entry]) -> Vec<(&str, usize)> {
        all.iter().map(|entry| (entry.program.as_str(), entry.windows.len())).collect()
    }

    #[test]
    fn windows_stand_beside_their_program() {
        let windows = windows(&["mail", "files", "mail", "files", "", ""]);
        let chosen = ["terminal", "files"].map(String::from);
        let apart = entries(&windows, &chosen, false);
        let kept = [("terminal", 0), ("files", 1), ("files", 1)];
        assert_eq!(told(&apart), [kept.as_slice(), &[("mail", 1), ("mail", 1), ("", 1), ("", 1)]].concat());
        assert_eq!(apart.iter().filter(|entry| entry.is_chosen).count(), 3);
        let joined = entries(&windows, &chosen, true);
        assert_eq!(told(&joined), [("terminal", 0), ("files", 2), ("mail", 2), ("", 1), ("", 1)]);
        assert_eq!(entries(&[], &[], true), []);
    }

    #[test]
    fn the_used_window_is_always_there() {
        let windows = windows(&["a", "b", "c", "d"]);
        let all = entries(&windows, &[], false);
        let mut some = all.clone();
        fit(&mut some, 2, Some(windows[3].0));
        assert_eq!(some, [all[0].clone(), all[3].clone()]);
        some.clone_from(&all);
        fit(&mut some, 0, None);
        assert_eq!(some, all[..1]);
        fit(&mut some, 9, Some(windows[0].0));
        assert_eq!(some.len(), 1);
    }
}
