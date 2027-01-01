use std::process::Command;
use std::time::{Duration, Instant};

use alovira::access::AccessNode;
use alovira::context::Viewport;
use alovira::input::{Event, Key as Press};
use alovira::text::TextEngine;
use alovira::{Context, Ui, vec2};
use plumora_busy::{Process, allowed};
use plumora_look::words::{Language, Words};
use plumora_look::{Desktop, Program};

use super::Tasks;
use crate::rows::Key;

struct Seen {
    ctx: Context,
    time: f64,
    size: (f32, f32),
}

impl Seen {
    fn new(size: (f32, f32)) -> Self {
        let mut ctx = Context::new(TextEngine::new());
        ctx.set_accessibility(true);
        Self { ctx, time: 0.0, size }
    }

    /// What a screen reader knows then.
    fn draw(&mut self, events: Vec<Event>, mut show: impl FnMut(&mut Ui)) -> Vec<AccessNode> {
        self.time += 0.016;
        let size = vec2(self.size.0, self.size.1);
        let drawn = self.ctx.run(Viewport::new(size, 1.0), self.time, events, |ctx| Ui::root(ctx, &mut show));
        drawn.access.unwrap_or_default()
    }
}

/// The process of a child, in a window that has seen it.
fn find(seen: &mut Seen, tasks: &mut Tasks, desktop: &mut Desktop, id: u32) -> Process {
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_secs(20) {
        seen.draw(Vec::new(), |ui| tasks.draw_window(ui, desktop));
        let look = tasks.look.as_ref().map(|(_, look)| &look.reading.all);
        if let Some((process, _)) = look.and_then(|all| all.iter().find(|(process, _)| process.id == id)) {
            return process.clone();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("nobody has seen it");
}

#[test]
fn somebody_chooses_where_a_program_runs() {
    if plumora_busy::processors().len() < 2 {
        return;
    }
    for language in ["en", "ar"] {
        let mut child = Command::new("sleep").arg("60").spawn().unwrap();
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        let (mut seen, mut tasks) = (Seen::new((860.0, 620.0)), Tasks { tab: 1, ..Tasks::default() });
        let process = find(&mut seen, &mut tasks, &mut desktop, child.id());
        tasks.chosen = Some(Key::Process(process.id, process.began));
        // From the middle on, so that nobody comes to the button that ends it.
        let mut steps = (0..43).map(|step| 430.0 + step as f32 * if language == "ar" { -10.0 } else { 10.0 });
        while tasks.popup().is_none() {
            let at = vec2(steps.next().expect("no button"), 620.0 - 30.0);
            for event in [Event::PointerMoved(at), Event::PointerDown, Event::PointerUp] {
                seen.draw(vec![event], |ui| tasks.draw_window(ui, &mut desktop));
            }
        }
        assert!(tasks.ending.is_none());
        let size = tasks.popup().unwrap().size;
        let mut menu = Seen::new((size.0 as f32, size.1 as f32));
        // The first row is all of them, and without that only the first one is left.
        for key in [Press::Down, Press::Enter] {
            menu.draw(vec![Event::Key(key)], |ui| _ = tasks.draw_popup(ui, &mut desktop));
        }
        assert!(tasks.popup().is_some());
        assert_eq!(allowed(&process).map(|all| all.len()), Some(1));
        for key in [Press::Enter, Press::Escape] {
            menu.draw(vec![Event::Key(key)], |ui| _ = tasks.draw_popup(ui, &mut desktop));
        }
        assert!(tasks.popup().is_none());
        assert!(allowed(&process).unwrap().len() > 1);
        child.kill().unwrap();
        child.wait().unwrap();
    }
}

#[path = "wide_tests.rs"]
mod wide;
