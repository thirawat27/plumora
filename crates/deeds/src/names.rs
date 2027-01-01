//! Gives many files other names at once, and shows first what they would be.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io::{self, ErrorKind};
use std::path::Path;

use plumora_files::{halves, is_name};
use rustix::fs::{RenameFlags, renameat_with};

use crate::one::rename;
use crate::place::Folder;

/// How the new names come from the old ones. The ends, such as `.txt`, stay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    /// `{name}` is the old name and `{number}` counts.
    pub form: String,
    /// This is replaced in the old name, if there is something here.
    pub find: String,
    pub with: String,
    /// The number of the first one.
    pub first: u32,
}

impl Default for Pattern {
    fn default() -> Self {
        Self { form: "{name}".into(), find: String::new(), with: String::new(), first: 1 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// No file can be called like this.
    NoName,
    /// Another one of them gets the same.
    Twice,
    /// Something else in the folder has it.
    Taken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub from: OsString,
    pub to: OsString,
    pub wrong: Option<Wrong>,
}

/// What the names would be. `others` has everything that is in the folder.
pub fn changes(names: &[OsString], pattern: &Pattern, others: &HashSet<OsString>) -> Vec<Change> {
    let digits = (pattern.first as usize + names.len()).saturating_sub(1).to_string().len();
    let new = |(at, name): (usize, &OsString)| {
        let number = format!("{:0digits$}", pattern.first as usize + at);
        let (stem, end) = halves(name);
        // A name that is no text stays whole, as long as nobody changes something in it.
        if pattern.form == "{name}" && pattern.find.is_empty() {
            return name.clone();
        }
        let stem = stem.to_string_lossy();
        let stem = if pattern.find.is_empty() { stem.into_owned() } else { stem.replace(&pattern.find, &pattern.with) };
        // The number first: the old name could have such a word in it.
        let mut parts = pattern.form.split("{name}").map(|part| part.replace("{number}", &number));
        let first = parts.next().unwrap_or_default();
        let mut all = OsString::from(parts.fold(first, |all, part| all + &stem + &part).trim());
        // An end alone would be a hidden file without a name.
        if !all.is_empty() {
            all.push(end);
        }
        all
    };
    let new: Vec<OsString> = names.iter().enumerate().map(new).collect();
    let mut counts: HashMap<&OsStr, usize> = HashMap::new();
    new.iter().for_each(|name| *counts.entry(name).or_default() += 1);
    let own: HashSet<&OsString> = names.iter().collect();
    let wrong = |from: &OsString, to: &OsString| {
        if from == to {
            return None;
        }
        // Names that are no text were there before, and can stay.
        if to.to_str().is_some_and(|name| !is_name(name)) || to.len() > 255 {
            Some(Wrong::NoName)
        } else if counts[to.as_os_str()] > 1 {
            Some(Wrong::Twice)
        } else if others.contains(to) && !own.contains(to) {
            Some(Wrong::Taken)
        } else {
            None
        }
    };
    names
        .iter()
        .zip(&new)
        .map(|(from, to)| Change { from: from.clone(), to: to.clone(), wrong: wrong(from, to) })
        .collect()
}

/// Gives the names, in an order in which none is in the way of another. Says what was done, and what went wrong first.
#[allow(clippy::type_complexity)]
pub fn give(folder: &Path, all: &[(OsString, OsString)]) -> (Vec<(OsString, OsString)>, Option<(OsString, io::Error)>) {
    let mut done = Vec::new();
    let open = match Folder::open(folder) {
        Ok(open) => open,
        Err(error) => return (done, all.first().map(|(from, _)| (from.clone(), error))),
    };
    // What it was called at first, what it is called now, and what it will be called.
    let mut waiting: Vec<(OsString, OsString, OsString)> =
        all.iter().filter(|(from, to)| from != to).map(|(from, to)| (from.clone(), from.clone(), to.clone())).collect();
    while !waiting.is_empty() {
        let has = |name: &OsString, all: &[(OsString, OsString, OsString)]| all.iter().any(|(_, now, _)| now == name);
        // One whose new name no other one of them still has.
        let free = waiting.iter().position(|(_, now, to)| now == to || !has(to, &waiting));
        let at = free.unwrap_or(0);
        let (first, now, to) = waiting.swap_remove(at);
        let result = if free.is_some() {
            if now == to { Ok(()) } else { rename((&open, &now), (&open, &to)) }
        } else {
            // They stand in a circle, so two of them change places.
            let other = waiting.iter_mut().find(|(_, other, _)| *other == to);
            let result = renameat_with(&open.fd, &now, &open.fd, &to, RenameFlags::EXCHANGE).map_err(io::Error::from);
            if let (Ok(()), Some(other)) = (&result, other) {
                other.1 = now;
            }
            result
        };
        if let Err(error) = result {
            // Those that have changed places already are not where they were.
            let moved = waiting.into_iter().filter(|(first, now, _)| first != now);
            done.extend(moved.map(|(first, now, _)| (first, now)));
            return (
                done,
                Some((first, if error.kind() == ErrorKind::NotFound { ErrorKind::NotFound.into() } else { error })),
            );
        }
        done.push((first, to));
    }
    (done, None)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::ffi::OsString;
    use std::fs;
    use std::os::unix::ffi::OsStringExt;

    use super::{Pattern, Wrong, changes, give};

    fn names(all: &[&str]) -> Vec<OsString> {
        all.iter().map(OsString::from).collect()
    }

    #[test]
    fn names_are_shown_before_they_are_given() {
        let all = names(&["a.jpg", "b.tar.gz", "ก.txt"]);
        let others: HashSet<OsString> = names(&["a.jpg", "b.tar.gz", "ก.txt", "other.jpg"]).into_iter().collect();
        let of = |form: &str, find: &str, with: &str| {
            let pattern = Pattern { form: form.into(), find: find.into(), with: with.into(), first: 9 };
            changes(&all, &pattern, &others)
                .into_iter()
                .map(|it| (it.to.into_string().unwrap(), it.wrong))
                .collect::<Vec<_>>()
        };
        let ok = |names: [&str; 3]| names.map(|name| (name.to_string(), None)).to_vec();
        assert_eq!(of("{name}", "", ""), ok(["a.jpg", "b.tar.gz", "ก.txt"]));
        assert_eq!(of("Trip {number}", "", ""), ok(["Trip 09.jpg", "Trip 10.tar.gz", "Trip 11.txt"]));
        assert_eq!(of("{number} {name}", "a", "x"), ok(["09 x.jpg", "10 b.tar.gz", "11 ก.txt"]));
        assert_eq!(of("other", "", "")[0], ("other.jpg".into(), Some(Wrong::Taken)));
        assert_eq!(of("a/b", "", "")[0].1, Some(Wrong::NoName));
        assert_eq!(of("", "", "")[0].1, Some(Wrong::NoName));
        let same = changes(&names(&["a.x", "b.x"]), &Pattern { form: "c".into(), ..Pattern::default() }, &others);
        assert!(same.iter().all(|it| it.wrong == Some(Wrong::Twice)));
        // The old name of one can be the new one of another.
        let turned = changes(
            &names(&["a.jpg", "b.jpg"]),
            &Pattern { find: "a".into(), with: "b".into(), ..Pattern::default() },
            &others,
        );
        assert_eq!(turned[0].wrong, Some(Wrong::Twice));
        let odd = OsString::from_vec(b"\xff.x".to_vec());
        assert_eq!(changes(std::slice::from_ref(&odd), &Pattern::default(), &others)[0].to, odd);
    }

    #[test]
    fn names_go_around_without_losing_a_file() {
        let folder = std::env::temp_dir().join(format!("plumora-names-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let set = || ["a", "b", "c", "d"].iter().for_each(|name| fs::write(folder.join(name), name).unwrap());
        let text = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
        set();
        let pairs = |all: &[(&str, &str)]| all.iter().map(|(from, to)| (from.into(), to.into())).collect::<Vec<_>>();
        let all = pairs(&[("a", "b"), ("b", "c"), ("c", "a"), ("d", "e")]);
        let (done, failed) = give(&folder, &all);
        assert!(failed.is_none() && done.len() == 4, "{failed:?}");
        assert_eq!(["a", "b", "c", "d", "e"].map(text), ["c", "a", "b", "", "d"]);
        // And back again.
        let back: Vec<_> = done.into_iter().map(|(from, to)| (to, from)).collect();
        assert!(give(&folder, &back).1.is_none());
        assert_eq!(["a", "b", "c", "d", "e"].map(text), ["a", "b", "c", "d", ""]);
        // Something that nobody has counted with is not replaced.
        let (done, failed) = give(&folder, &pairs(&[("a", "x"), ("b", "d")]));
        assert_eq!((done.len(), failed.unwrap().0), (1, "b".into()));
        assert_eq!(["x", "b", "d"].map(text), ["a", "b", "d"]);
        fs::remove_dir_all(folder).unwrap();
    }
}
