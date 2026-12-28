//! What the lock says to a screen reader. Whoever is on the bus for screen readers can ask a program for anything, so
//! this is a process of its own, at the end of a pipe that leads only away from the lock: nothing comes back through
//! it, no click, no text, and no reason to wait. It gets the names of what can be seen, and nothing of the password,
//! not even whether there is one.

use crate::access::tree;
use crate::shell::told::{self, Part};
use crate::words::{Language, Word};
use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, TreeUpdate};
use accesskit_unix::Adapter;
use alovira::access::{AccessNode, Role};
use alovira::prelude::{Id, rect, vec2};
use serde_json::{Value, json};
use std::fs::File;
use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// One that has ended is not started again sooner.
const PAUSE: Duration = Duration::from_secs(10);
/// Longer names are cut, so that all of them have room in the pipe.
const LONGEST: usize = 500;
/// The news come so long after the rest, because nobody hears what is there from the start.
const NEWS: Duration = Duration::from_millis(120);

/// The only kinds of parts that are told.
const ROLES: [(&str, Role); 4] = [
    ("field", Role::PasswordInput),
    ("button", Role::Button),
    ("line", Role::ListItem),
    ("text", Role::Label),
];

fn name_of(role: Role) -> Option<&'static str> {
    let role = if role == Role::Heading { Role::Label } else { role };
    ROLES.iter().find(|(_, known)| *known == role).map(|(name, _)| *name)
}

/// The end of the lock.
pub struct Voice {
    title: String,
    child: Option<(Child, PipeWriter)>,
    again: Option<Instant>,
    last: String,
    said: String,
    news: Option<(u64, String)>,
}

impl Voice {
    /// The first thing that is heard is the title.
    pub fn new(title: String) -> Self {
        Self { title, child: None, again: None, last: String::new(), said: String::new(), news: None }
    }

    /// Tells what can be seen now, if that is something else than before. It never waits.
    pub fn tell(&mut self, parts: &[Part], focus: Option<Id>, now: Instant) {
        let next = self.write(parts, focus);
        if self.last == next {
            return;
        }
        self.last = next;
        if self.send() || self.again.is_some_and(|again| now < again) {
            return;
        }
        self.again = Some(now + PAUSE);
        self.child = start().inspect_err(|error| eprintln!("the lock cannot be heard: {error}")).ok();
        self.send();
    }

    /// Only names and what they belong to. There is no place for what is in a field.
    fn write(&mut self, parts: &[Part], focus: Option<Id>) -> String {
        let said = parts.iter().find(|part| part.is_news).map(|part| part.node.name.clone());
        self.follow(said.unwrap_or_default());
        let cut = |text: &str| text.chars().take(LONGEST).collect::<String>();
        let known = parts.iter().filter(|part| !part.is_news);
        let known = known.filter_map(|part| {
            Some(json!([part.node.id.value(), name_of(part.node.role)?, cut(&part.node.name)]))
        });
        let all = json!({
            "title": self.title,
            "focus": focus.map(Id::value),
            "parts": known.collect::<Vec<_>>(),
            "news": self.news.as_ref().map(|(number, text)| json!([number, cut(text)])),
        });
        format!("{all}\n")
    }

    /// The last news stay, or everybody would see when somebody begins to type after a mistake. What is said again
    /// gets a new number, and what is left of a longer sentence is not said again.
    fn follow(&mut self, said: String) {
        let before = std::mem::replace(&mut self.said, said);
        if !self.said.is_empty() && !before.contains(&self.said) {
            let number = self.news.as_ref().map_or(0, |(number, _)| number + 1);
            self.news = Some((number, self.said.clone()));
        }
    }

    /// One that does not read, or that has ended, is of no use any more.
    fn send(&mut self) -> bool {
        let Some((_, pipe)) = &mut self.child else { return false };
        let is_sent = pipe.write(self.last.as_bytes()).is_ok_and(|length| length == self.last.len());
        if !is_sent {
            self.end();
        }
        is_sent
    }

    fn end(&mut self) {
        if let Some((mut child, _)) = self.child.take() {
            _ = child.kill();
            std::thread::spawn(move || child.wait());
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.end();
    }
}

fn start() -> std::io::Result<(Child, PipeWriter)> {
    let (its, own) = std::io::pipe()?;
    rustix::io::ioctl_fionbio(&own, true)?;
    let mut command = Command::new("/proc/self/exe");
    command.arg("lock-voice").stdin(Stdio::from(OwnedFd::from(its))).stdout(Stdio::null());
    Ok((command.spawn()?, own))
}

/// Turns a line back into parts. Each has a place of its own that says nothing about the real one.
fn read(line: &str) -> Option<Heard> {
    let all: Value = serde_json::from_str(line).ok()?;
    let mut parts = Vec::new();
    for (index, part) in all["parts"].as_array()?.iter().enumerate() {
        let (_, role) = ROLES.iter().find(|(name, _)| part[1] == *name)?;
        let place = rect(0.0, 40.0 * index as f32, 400.0, 36.0);
        let node = AccessNode::new(Id::from_value(part[0].as_u64()?), *role, place, part[2].as_str()?);
        let can_focus = told::is_control(*role);
        parts.push(Part { node, group: None, is_news: false, can_focus, is_at: false, ends: None });
    }
    let news = &all["news"];
    if let (Some(number), Some(text)) = (news[0].as_u64(), news[1].as_str()) {
        parts.push(told::news(number, text));
    }
    let focus = all["focus"].as_u64().map(Id::from_value);
    Some(Heard { title: all["title"].as_str()?.to_string(), focus, parts })
}

struct Heard {
    title: String,
    focus: Option<Id>,
    parts: Vec<Part>,
}

impl Heard {
    /// Nothing here offers to be clicked or filled.
    fn tree(&self, has_news: bool) -> TreeUpdate {
        let size = vec2(400.0, 40.0 * self.parts.len() as f32);
        let mut tree = tree(&self.title, size, 1.0, &self.parts, self.focus, has_news);
        for (_, node) in &mut tree.nodes {
            let can_focus = node.supports_action(Action::Focus);
            node.clear_actions();
            if can_focus {
                node.add_action(Action::Focus);
            }
        }
        tree
    }
}

type Last = Arc<Mutex<Heard>>;

fn open(last: &Last) -> MutexGuard<'_, Heard> {
    last.lock().unwrap_or_else(|error| error.into_inner())
}

enum Event {
    Line(String),
    /// A screen reader has got the tree.
    Ready,
}

struct Give(Last, Sender<Event>);
struct Nothing;

impl ActivationHandler for Give {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        _ = self.1.send(Event::Ready);
        Some(open(&self.0).tree(false))
    }
}

impl ActionHandler for Nothing {
    fn do_action(&mut self, _: ActionRequest) {}
}

impl DeactivationHandler for Nothing {
    fn deactivate_accessibility(&mut self) {}
}

/// The whole life of this process. It ends with the lock.
pub fn speak(input: OwnedFd) {
    let (give, take) = channel();
    let lines = give.clone();
    std::thread::spawn(move || {
        for line in BufReader::new(File::from(input)).lines().map_while(Result::ok) {
            _ = lines.send(Event::Line(line));
        }
        // Whatever the bus is doing.
        std::process::exit(0);
    });
    let mut known: Option<(Adapter, Last)> = None;
    while let Ok(event) = take.recv() {
        match (event, &mut known) {
            (Event::Line(line), known) => {
                let Some(heard) = read(&line) else { continue };
                if let Some((adapter, last)) = known {
                    let next = heard.tree(true);
                    *open(last) = heard;
                    adapter.update_if_active(|| next);
                } else {
                    let last = Arc::new(Mutex::new(heard));
                    let adapter = Adapter::new(Give(last.clone(), give.clone()), Nothing, Nothing);
                    *known = Some((adapter, last));
                }
            }
            (Event::Ready, Some((adapter, last))) => {
                // The title is only read when the window gets the keyboard, not when it has had it from the start.
                std::thread::sleep(NEWS);
                adapter.update_window_focus_state(true);
                std::thread::sleep(NEWS);
                let next = open(last).tree(true);
                adapter.update_if_active(|| next);
            }
            (Event::Ready, None) => {}
        }
    }
}

/// What the simple lock has to tell: its field, and what went wrong.
pub fn simple(said: &str) -> (Vec<Part>, Option<Id>) {
    let id = Id::new("secret");
    let name = Language::of_session().say(Word::Password).to_string();
    let node = AccessNode::new(id, Role::PasswordInput, rect(0.0, 0.0, 1.0, 1.0), name);
    let field = Part { node, group: None, is_news: false, can_focus: true, is_at: false, ends: None };
    let news = (!said.is_empty()).then(|| told::news(0, said));
    ([field].into_iter().chain(news).collect(), Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::NodeId;

    #[test]
    fn the_same_mistake_is_said_again_and_typing_changes_nothing() {
        let mut voice = Voice::new(String::new());
        let mut write = |said: &str| {
            let (parts, focus) = simple(said);
            voice.write(&parts, focus)
        };
        let first = write("");
        assert_eq!(first, write(""));
        let wrong = write("Wrong. Caps Lock is on");
        assert_ne!(first, wrong);
        // The first letter takes the mistake away.
        assert_eq!(wrong, write("Caps Lock is on"));
        assert_eq!(wrong, write(""));
        assert_ne!(wrong, write("Wrong. Caps Lock is on"));
    }

    #[test]
    fn only_names_come_through_and_nothing_can_be_done() {
        let mut voice = Voice::new("Lock screen".to_string());
        let (mut parts, focus) = simple("Wrong");
        parts[0].node.value = Some("letmein".to_string());
        parts[0].node.number = Some(alovira::access::NumericValue::new(7.0, 0.0, 9.0, 1.0));
        let other = |role, name: &str| {
            let node = AccessNode::new(Id::new(name), role, rect(0.0, 0.0, 9.0, 9.0), name);
            Part { node, ..parts[0].clone() }
        };
        let (button, slider) = (other(Role::Button, "Sleep\n\"now\""), other(Role::Slider, "letmein"));
        parts.extend([button, slider]);
        let line = voice.write(&parts, focus);
        assert!(!line.contains("letmein") && !line.contains("7.0") && line.lines().count() == 1, "{line}");
        let tree = read(&line).unwrap().tree(true);
        assert_eq!(tree.focus, NodeId(Id::new("secret").value()));
        let labels: Vec<_> = tree.nodes.iter().filter_map(|(_, node)| node.label()).collect();
        assert_eq!(labels, ["Password", "Sleep\n\"now\"", "Wrong", "Lock screen"]);
        for (_, node) in &tree.nodes {
            for action in [Action::Click, Action::SetValue, Action::ReplaceSelectedText, Action::Increment] {
                assert!(!node.supports_action(action), "{node:?}");
            }
        }
        assert!(read("").is_none() && read("[]").is_none() && read(r#"{"parts":[[1,"x","y"]]}"#).is_none());
    }

    #[test]
    fn one_that_does_not_read_is_left_alone() {
        let mut voice = Voice::new(String::new());
        let (its, own) = std::io::pipe().unwrap();
        rustix::io::ioctl_fionbio(&own, true).unwrap();
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        voice.child = Some((child, own));
        voice.last = "x".repeat(LONGEST * 20);
        let start = Instant::now();
        assert!((0..1000).any(|_| !voice.send()) && voice.child.is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
        drop(its);
    }
}
