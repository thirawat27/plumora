//! Choosing the program for a role. It goes into the files that all desktops read.

use std::{fs, io};

use crate::folders::Folders;
use crate::usual::{FILES, Role};

const PART: &str = "[Default Applications]";

/// From now on it opens what belongs to this role.
pub fn choose(role: Role, id: &str) -> io::Result<()> {
    change(FILES[usize::from(role == Role::Terminal)], |old| {
        if role == Role::Terminal { with_terminal(old, id) } else { with_kinds(old, role.kinds(), id) }
    })
}

/// From now on it opens files of this kind, such as `image/png`.
pub fn choose_kind(kind: &str, id: &str) -> io::Result<()> {
    change(FILES[0], |old| with_kinds(old, &[kind], id))
}

fn change(name: &str, with: impl FnOnce(&str) -> String) -> io::Result<()> {
    let folders = Folders::of_session();
    let folder = folders.own_choices().ok_or_else(|| io::Error::other("HOME is not set"))?;
    let file = folder.join(name);
    let old = match fs::read_to_string(&file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        old => old.unwrap_or_default(),
    };
    plumora_base::write_whole(&file, with(&old).as_bytes())
}

/// The first one counts, and the others are for when it is gone.
fn with_terminal(old: &str, id: &str) -> String {
    let name = format!("{id}.desktop");
    let rest = old.lines().filter(|line| line.trim() != name);
    [name.as_str()].into_iter().chain(rest).map(|line| format!("{line}\n")).collect()
}

fn with_kinds(old: &str, kinds: &[&str], id: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut is_inside = false;
    for line in old.lines() {
        if line.trim_start().starts_with('[') {
            is_inside = line.trim() == PART;
        }
        let key = line.split_once('=').map(|(key, _)| key.trim());
        if !(is_inside && key.is_some_and(|key| kinds.contains(&key))) {
            lines.push(line.into());
        }
    }
    let place = lines.iter().position(|line| line.trim() == PART).unwrap_or_else(|| {
        if lines.last().is_some_and(|line| !line.is_empty()) {
            lines.push(String::new());
        }
        lines.push(PART.into());
        lines.len() - 1
    });
    lines.splice(place + 1..place + 1, kinds.iter().map(|kind| format!("{kind}={id}.desktop")));
    lines.into_iter().map(|line| line + "\n").collect()
}

#[cfg(test)]
mod tests {
    use super::{with_kinds, with_terminal};

    #[test]
    fn a_choice_leaves_the_rest_alone() {
        let old =
            "# mine\n[Added Associations]\na/b=x.desktop\n\n[Default Applications]\na/b=old.desktop\nc/d=y.desktop\n";
        let new =
            "# mine\n[Added Associations]\na/b=x.desktop\n\n[Default Applications]\na/b=new.desktop\nc/d=y.desktop\n";
        assert_eq!(with_kinds(old, &["a/b"], "new"), new);
        assert_eq!(with_kinds("", &["a/b"], "new"), "[Default Applications]\na/b=new.desktop\n");
        let added = "[Other]\nq=1\n\n[Default Applications]\na/b=new.desktop\n";
        assert_eq!(with_kinds("[Other]\nq=1\n", &["a/b"], "new"), added);
    }

    #[test]
    fn a_chosen_terminal_comes_first() {
        assert_eq!(with_terminal("a.desktop\nb.desktop\n", "b"), "b.desktop\na.desktop\n");
    }
}
