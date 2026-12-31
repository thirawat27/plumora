//! The commands of the computer.

use std::sync::mpsc::{Receiver, channel};
use std::thread;

use plumora_look::programs::{can_run, commands};
use plumora_look::words::{Words, to_say};
use plumora_look::{Picture, picture};

use super::view::{Row, Sign};

const TERMINAL: Picture = picture!("icons", "terminal");
const MOST: usize = 40;

/// They are read while somebody already types.
pub struct Commands {
    comes: Option<Receiver<Vec<String>>>,
    all: Vec<String>,
}

impl Commands {
    pub fn read() -> Self {
        let (sender, comes) = channel();
        thread::spawn(move || sender.send(commands()));
        Self { comes: Some(comes), all: Vec::new() }
    }

    pub fn rows(&mut self, line: &str, words: &Words) -> Vec<Row> {
        if let Some(all) = self.comes.as_ref().and_then(|comes| comes.try_recv().ok()) {
            (self.all, self.comes) = (all, None);
        }
        let about = |is_typed| if is_typed { words.say(to_say("Run a command")).to_string() } else { String::new() };
        let row = |(number, (title, is_typed)): (usize, (String, bool))| Row {
            number: number as u32,
            title,
            about: about(is_typed),
            sign: Sign::Picture(TERMINAL),
            can: true,
        };
        fitting(&self.all, line, can_run(line)).into_iter().enumerate().map(row).collect()
    }
}

/// What was typed comes first if it can run, and then the commands that begin with it, and the others that have it.
fn fitting(all: &[String], line: &str, can: bool) -> Vec<(String, bool)> {
    let own = can.then(|| (line.to_string(), true));
    if line.is_empty() || line.contains(char::is_whitespace) {
        return own.into_iter().collect();
    }
    let mut others: Vec<&String> = all.iter().filter(|name| name.as_str() != line && name.contains(line)).collect();
    // The shortest is the closest to what was typed.
    others.sort_by_key(|name| (!name.starts_with(line), name.len()));
    own.into_iter().chain(others.into_iter().map(|name| (name.clone(), false))).take(MOST).collect()
}

#[cfg(test)]
mod tests {
    use super::fitting;

    #[test]
    fn what_was_typed_comes_before_what_it_could_become() {
        let all = ["convert", "tools-of-others", "top", "topgrade", "vert"].map(String::from);
        let names = |line, can| fitting(&all, line, can).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(names("top", true), ["top", "topgrade"]);
        assert_eq!(names("vert", true), ["vert", "convert"]);
        assert_eq!(names("to", false), ["top", "topgrade", "tools-of-others"]);
        assert_eq!(names("top -d 1", true), ["top -d 1"]);
        assert!(names("", false).is_empty() && names("no such", false).is_empty());
    }
}
