//! The settings of GNOME, which all programs of GTK read. `gsettings` comes with GTK on every distribution.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::before::{self, Kept};
use crate::look::Wish;

pub struct Gnome {
    program: PathBuf,
    file: PathBuf,
    kept: Vec<Kept>,
    /// The settings that there are, by where they are. Not every version of GNOME has all of them.
    known: HashMap<String, Vec<String>>,
}

impl Gnome {
    pub fn new(program: PathBuf, file: PathBuf) -> Self {
        let kept = before::read(&file);
        Self { program, file, kept, known: HashMap::new() }
    }

    /// What was there before is written down first. What is not wished any more goes back.
    pub fn wish(&mut self, wishes: &[Wish]) -> Result<(), String> {
        let is_wished = |kept: &Kept| wishes.iter().any(|(place, key, _)| *place == kept.place && *key == kept.key);
        let (stay, gone) = self.kept.drain(..).partition(is_wished);
        self.kept = stay;
        self.restore(&gone)?;
        let mut news = Vec::new();
        for (place, key, value) in wishes {
            if !self.knows(place, key)? {
                continue;
            }
            match self.kept.iter_mut().find(|kept| kept.place == *place && kept.key == *key) {
                Some(kept) if kept.ours == *value => continue,
                Some(kept) => kept.ours.clone_from(value),
                None => {
                    let was = self.run(&["get", place, key])?;
                    let (place, key) = (place.to_string(), key.to_string());
                    self.kept.push(Kept { place, key, was, ours: value.clone() });
                }
            }
            news.push((place, key, value));
        }
        before::write(&self.file, &self.kept).map_err(|error| format!("{}: {error}", self.file.display()))?;
        for (place, key, value) in news {
            self.run(&["set", place, key, value])?;
        }
        Ok(())
    }

    pub fn go_back(&mut self) -> Result<(), String> {
        let all = std::mem::take(&mut self.kept);
        let done = self.restore(&all);
        if done.is_err() {
            // Perhaps the next time.
            self.kept = all;
            return done;
        }
        before::write(&self.file, &[]).map_err(|error| format!("{}: {error}", self.file.display()))
    }

    /// What somebody else has changed meanwhile stays.
    fn restore(&mut self, all: &[Kept]) -> Result<(), String> {
        for Kept { place, key, was, ours } in all {
            if self.run(&["get", place, key])? != *ours {
                continue;
            }
            // Mostly nobody had chosen anything, and then nothing is left of it.
            self.run(&["reset", place, key])?;
            if self.run(&["get", place, key])? != *was {
                self.run(&["set", place, key, was])?;
            }
        }
        Ok(())
    }

    fn knows(&mut self, place: &str, key: &str) -> Result<bool, String> {
        if !self.known.contains_key(place) {
            let places = self.run(&["list-schemas"])?;
            let keys = if places.lines().any(|known| known == place) {
                self.run(&["list-keys", place])?.lines().map(str::to_string).collect()
            } else {
                Vec::new()
            };
            self.known.insert(place.to_string(), keys);
        }
        Ok(self.known[place].iter().any(|known| known == key))
    }

    fn run(&self, words: &[&str]) -> Result<String, String> {
        let name = self.program.display();
        let ran = Command::new(&self.program).args(words).stdin(Stdio::null()).output().map_err(|error| {
            if error.kind() == ErrorKind::NotFound { format!("there is no {name}") } else { format!("{name}: {error}") }
        })?;
        if ran.status.success() {
            return Ok(String::from_utf8_lossy(&ran.stdout).trim_end().to_string());
        }
        Err(format!("{name} {}: {}", words.join(" "), String::from_utf8_lossy(&ran.stderr).trim()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::Gnome;

    /// Keeps each setting in a file of its own, and knows only two of them.
    const STAND_IN: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
case $1 in
list-schemas) echo a.b ;;
list-keys) printf 'one\ntwo\n' ;;
get) cat "$3" 2> /dev/null || echo "'usual'" ;;
set) echo "$4" > "$3" ;;
reset) rm -f "$3" ;;
esac
"#;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("plumora-guests-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join("gsettings");
        // Another process writes it: one that a test starts at this moment would hold the open file otherwise.
        fs::write(folder.join("text"), STAND_IN).unwrap();
        let copied = Command::new("install").args(["-m", "755"]).arg(folder.join("text")).arg(program).status();
        assert!(copied.unwrap().success());
        folder
    }

    fn gnome(folder: &Path) -> Gnome {
        Gnome::new(folder.join("gsettings"), folder.join("before"))
    }

    #[test]
    fn everything_goes_back_even_after_a_crash() {
        let folder = folder("back");
        let is = |key: &str| fs::read_to_string(folder.join(key)).ok();
        fs::write(folder.join("one"), "'mine'\n").unwrap();
        let wish =
            |one: &str| vec![("a.b", "one", one.into()), ("a.b", "two", "'x'".into()), ("a.b", "no", "1".into())];
        gnome(&folder).wish(&wish("'ours'")).unwrap();
        assert_eq!((is("one").as_deref(), is("two").as_deref(), is("no")), (Some("'ours'\n"), Some("'x'\n"), None));
        // The first one has gone without a word.
        let mut second = gnome(&folder);
        second.wish(&wish("'other'")).unwrap();
        assert_eq!(is("one").as_deref(), Some("'other'\n"));
        second.go_back().unwrap();
        assert_eq!((is("one").as_deref(), is("two"), is("before")), (Some("'mine'\n"), None, None));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn what_somebody_else_has_changed_stays() {
        let folder = folder("stays");
        let mut gnome = gnome(&folder);
        gnome.wish(&[("a.b", "one", "'ours'".into())]).unwrap();
        fs::write(folder.join("one"), "'theirs'\n").unwrap();
        gnome.go_back().unwrap();
        assert_eq!(fs::read_to_string(folder.join("one")).unwrap(), "'theirs'\n");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_system_without_it_says_so() {
        let mut gnome = Gnome::new("/nowhere/gsettings".into(), "/nowhere/before".into());
        assert_eq!(gnome.wish(&[("a.b", "one", "1".into())]).unwrap_err(), "there is no /nowhere/gsettings");
        assert!(gnome.go_back().is_ok());
    }
}
