//! Draws the window in many ways, and uses it with the keys and with clicks.

use std::process::{Child, Command};
use std::time::Duration;

use alovira::Vec2;
use alovira::access::AccessNode;
use alovira::input::{Event, Key as Press, Modifiers};
use alovira::vec2;
use plumora_busy::{Process, State};
use plumora_look::words::{Language, Words};
use plumora_look::{Ask, Desktop, Program};

use super::{Seen, Tasks, find};
use crate::columns::{ALL, Column};
use crate::kept::Kept;
use crate::rows::Key;
use crate::state::{COMPUTER, PROCESSES, TABS};

struct Window {
    seen: Seen,
    tasks: Tasks,
    desktop: Desktop,
}

impl Window {
    fn new(size: (f32, f32), language: &str, tasks: Tasks) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        Self { seen: Seen::new(size), tasks, desktop }
    }

    fn draw(&mut self, events: Vec<Event>) -> Vec<AccessNode> {
        self.seen.draw(events, |ui| self.tasks.draw_window(ui, &mut self.desktop))
    }

    /// Where the one with this name lies. That hangs on the fonts of the computer.
    fn place(&mut self, name: &str) -> Vec2 {
        let all = self.draw(Vec::new());
        all.iter().find(|node| node.name == name).expect("nothing has this name").rect.center()
    }

    fn press(&mut self, key: Press) {
        self.draw(vec![Event::Key(key)]);
        // What it leads to can come with the next one.
        self.draw(Vec::new());
    }

    fn function(&mut self, number: u8) {
        self.desktop.function = Some(number);
        self.draw(Vec::new());
    }

    /// Draws the menu that is open, with these keys.
    fn choose(&mut self, keys: &[Press]) {
        let size = self.tasks.popup().expect("no menu").size;
        let mut menu = Seen::new((size.0 as f32, size.1 as f32));
        for key in keys {
            menu.draw(vec![Event::Key(*key)], |ui| _ = self.tasks.draw_popup(ui, &mut self.desktop));
        }
    }

    /// A child that does nothing, chosen in the list.
    fn child(&mut self) -> (Child, Process) {
        let child = Command::new("sleep").arg("60").spawn().unwrap();
        let process = find(&mut self.seen, &mut self.tasks, &mut self.desktop, child.id());
        self.tasks.chosen = Some(Key::Process(process.id, process.began));
        // The rows stay where they are, until somebody wants something else.
        (self.tasks.order, self.tasks.rests) = (Column::Name, true);
        self.draw(Vec::new());
        // One more look can have been on its way.
        std::thread::sleep(Duration::from_millis(300));
        self.draw(Vec::new());
        self.tasks.shows.clone_from(&self.tasks.chosen);
        self.draw(Vec::new());
        self.draw(Vec::new());
        (child, process)
    }

    fn until(&mut self, what: &str, is: impl Fn(&Tasks) -> bool) {
        for _ in 0..1000 {
            self.draw(Vec::new());
            if is(&self.tasks) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never {what}");
    }
}

fn end(mut child: Child) {
    child.kill().unwrap();
    child.wait().unwrap();
}

fn processes(is_tree: bool) -> Tasks {
    Tasks { tab: PROCESSES, kept: Kept { is_tree, every: 500, ..Kept::default() }, ..Tasks::default() }
}

#[test]
fn every_page_can_be_drawn_in_every_size() {
    for (language, size) in [("en", (860.0, 620.0)), ("ar", (620.0, 400.0)), ("th", (1900.0, 1000.0))] {
        for tab in 0..TABS.len() {
            for columns in [None, Some(ALL.to_vec())] {
                let kept = Kept { is_tree: columns.is_some(), columns, every: 500 };
                let mut window = Window::new(size, language, Tasks { tab, kept, ..Tasks::default() });
                window.until("looked at", |tasks| {
                    tasks.look.as_ref().is_some_and(|(_, look)| tab != COMPUTER || look.machine.is_some())
                });
                window.draw(vec![Event::PointerMoved(vec2(300.0, 300.0)), Event::Scroll(vec2(0.0, -200.0))]);
                window.press(Press::Down);
            }
        }
    }
}

#[test]
fn the_keys_go_through_the_list() {
    let mut window = Window::new((860.0, 620.0), "en", processes(false));
    window.until("looked at", |tasks| tasks.look.is_some());
    window.press(Press::Down);
    let first = window.tasks.chosen.clone();
    assert!(first.is_some());
    window.press(Press::End);
    assert_ne!(window.tasks.chosen, first);
    // It can be seen, and has the keyboard.
    assert_eq!(window.tasks.focused, window.tasks.chosen);
    let at = window.tasks.chosen_at.unwrap();
    assert!(at.y > 200.0 && at.y < 570.0, "{at:?}");
    window.draw(vec![Event::Key(Press::Char('/')), Event::Text("/".into())]);
    window.draw(Vec::new());
    window.draw(vec![Event::Text("no such thing".into())]);
    assert_eq!(window.tasks.wanted, "no such thing");
    // A space is written there, and nothing rests.
    window.draw(vec![Event::Key(Press::Space), Event::Text(" ".into())]);
    assert!(!window.tasks.rests);
    window.press(Press::Escape);
    assert_eq!(window.tasks.wanted, "");
    window.press(Press::Space);
    assert!(window.tasks.rests);
}

#[test]
fn a_tree_folds_with_the_keys() {
    for (language, back, on) in [("en", Press::Left, Press::Right), ("ar", Press::Right, Press::Left)] {
        let mut window = Window::new((1200.0, 700.0), language, processes(false));
        let (child, process) = window.child();
        window.function(5);
        assert!(window.tasks.is_tree());
        let own = window.tasks.look.as_ref().unwrap().1.reading.all.iter().find(|(it, _)| it.id == std::process::id());
        let own = Key::Process(own.unwrap().0.id, own.unwrap().0.began);
        // From the child to this program, which it has as its parent, and that is folded then.
        window.press(back);
        assert_eq!(window.tasks.chosen.as_ref(), Some(&own));
        window.press(back);
        let is_shown = |window: &Window| {
            let key = Key::Process(process.id, process.began);
            window.tasks.rows(&window.desktop).iter().any(|row| row.key == key)
        };
        assert!(window.tasks.folded.contains(&own) && !is_shown(&window));
        window.press(on);
        assert!(window.tasks.folded.is_empty() && is_shown(&window));
        window.draw(vec![Event::Text("-".into())]);
        assert!(window.tasks.folded.contains(&own));
        window.draw(vec![Event::Text("+".into())]);
        assert!(window.tasks.folded.is_empty());
        end(child);
    }
}

#[test]
fn a_menu_lets_a_process_pause_and_end() {
    let mut window = Window::new((860.0, 620.0), "en", processes(false));
    let (mut child, process) = window.child();
    let state = |tasks: &Tasks| {
        let all = &tasks.look.as_ref().unwrap().1.reading.all;
        all.iter().find(|(it, _)| it.id == process.id).map(|(it, _)| it.state)
    };
    // The numbers rest, and still somebody sees what came of it.
    assert!(window.tasks.rests);
    window.function(9);
    window.choose(&[Press::Down, Press::Enter]);
    window.until("paused", |tasks| state(tasks) == Some(State::Paused));
    window.function(9);
    window.choose(&[Press::Down, Press::Enter]);
    window.until("awake", |tasks| state(tasks) == Some(State::Waits));
    window.function(9);
    window.choose(&[Press::Down, Press::Down, Press::Enter]);
    child.wait().unwrap();
    window.until("gone", |tasks| state(tasks).is_none() && tasks.ending.is_none());
}

#[test]
fn a_click_with_the_other_button_opens_a_menu() {
    let mut window = Window::new((860.0, 620.0), "en", processes(false));
    let (child, process) = window.child();
    let at: Vec2 = window.tasks.chosen_at.unwrap();
    window.draw(vec![Event::PointerMoved(at)]);
    window.draw(vec![Event::SecondaryClick]);
    // Details, priority, processors, command line.
    window.choose(&[Press::Down, Press::Enter]);
    assert!(window.tasks.about.is_some() && window.tasks.popup().is_none());
    window.until("known", |tasks| tasks.watch.as_ref().unwrap().about().is_some());
    // Nothing ends while it lies over the list.
    window.press(Press::Delete);
    assert!(window.tasks.about.is_some() && window.tasks.ending.is_none());
    window.press(Press::Escape);
    assert!(window.tasks.about.is_none());
    window.draw(vec![
        Event::Modifiers(Modifiers { ctrl: true, command: true, ..Modifiers::default() }),
        Event::Key(Press::Char('c')),
    ]);
    assert_eq!(window.tasks.asks(), Some(Ask::CopyText("sleep 60".into())));
    window.draw(vec![Event::Modifiers(Modifiers::default())]);
    // The priority is the second one, and the last one there is the lowest.
    window.function(10);
    window.choose(&[Press::Down, Press::Down, Press::Enter]);
    assert!(window.tasks.popup().is_some());
    window.choose(&[Press::Up, Press::Enter]);
    assert!(window.tasks.popup().is_none() && window.tasks.failed.is_none());
    window.until("lower", |tasks| {
        let all = &tasks.look.as_ref().unwrap().1.reading.all;
        all.iter().any(|(it, _)| it.id == process.id && it.nice == 10)
    });
    end(child);
}

#[test]
fn details_can_be_read_in_every_size() {
    for (language, size) in [("en", (860.0, 620.0)), ("ar", (620.0, 400.0)), ("th", (1900.0, 1000.0))] {
        let mut window = Window::new(size, language, processes(true));
        let (mut child, _) = window.child();
        window.press(Press::Enter);
        window.until("known", |tasks| tasks.watch.as_ref().unwrap().about().is_some_and(|known| known.is_some()));
        window.press(Press::PageDown);
        window.tasks.rests = false;
        child.kill().unwrap();
        child.wait().unwrap();
        // It was known while the numbers rested. It stays, and says that there is nothing any more.
        window.until("gone", |tasks| tasks.watch.as_ref().unwrap().about().is_some_and(|known| known.is_none()));
        window.press(Press::Escape);
        assert!(window.tasks.about.is_none());
    }
}

#[test]
fn columns_are_chosen_at_their_names() {
    let mut window = Window::new((860.0, 620.0), "en", processes(false));
    window.until("looked at", |tasks| tasks.look.is_some());
    let head = window.place("Processor");
    window.draw(vec![Event::PointerMoved(head)]);
    window.draw(vec![Event::SecondaryClick]);
    // After the first one come all columns, and the number is the second of them.
    window.choose(&[Press::Down, Press::Down, Press::Down, Press::Enter]);
    assert!(window.tasks.popup().is_some());
    let shown = [Column::Processor, Column::Memory, Column::Disk, Column::Id];
    assert_eq!(window.tasks.kept.columns.as_deref(), Some(&shown[..]));
}
