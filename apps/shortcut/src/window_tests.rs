use std::fs;
use std::path::PathBuf;

use alovira::access::{AccessNode, Role};
use alovira::context::Viewport;
use alovira::input::{Event, Key};
use alovira::text::TextEngine;
use alovira::{Context, Ui, vec2};
use plumora_look::files::FOLDER;
use plumora_look::programs::Program;
use plumora_look::words::{Language, Words};
use plumora_look::{Desktop, Icon, Program as _};

use super::{SIZE, Window};
use crate::form::Kind;
use crate::list::{One, What};

/// A window without a screen.
struct Seen {
    ctx: Context,
    time: f64,
    desktop: Desktop,
}

impl Seen {
    fn new(language: &str) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        let mut ctx = Context::new(TextEngine::new());
        ctx.set_accessibility(true);
        Self { ctx, time: 0.0, desktop }
    }

    /// What a screen reader knows then.
    fn draw(&mut self, window: &mut Window, events: Vec<Event>) -> Vec<AccessNode> {
        self.time += 0.016;
        let port = Viewport::new(vec2(SIZE.0 as f32, SIZE.1 as f32), 1.0);
        let desktop = &mut self.desktop;
        let drawn = self.ctx.run(port, self.time, events, |ctx| Ui::root(ctx, |ui| window.draw_window(ui, desktop)));
        drawn.access.unwrap_or_default()
    }
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("plumora-shortcut-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn nothing_lies_over_something_else_in_any_language() {
    for language in ["en", "th_TH.UTF-8", "ar_EG.UTF-8"] {
        for kind in Kind::ALL {
            let mut seen = Seen::new(language);
            let mut window = Window::new("/nowhere".into());
            window.form.turn(kind);
            seen.draw(&mut window, Vec::new());
            let all = seen.draw(&mut window, Vec::new());
            let of = |roles: &[Role]| all.iter().filter(|node| roles.contains(&node.role)).collect::<Vec<_>>();
            let fields = of(&[Role::TextInput, Role::SearchInput]);
            assert_eq!(fields.len(), 2, "{language}: {all:?}");
            let foot = of(&[Role::Button]).iter().map(|node| node.rect.min.y).fold(0.0, f32::max);
            for field in fields {
                assert!(field.rect.max.y < foot, "{language}: {all:?}");
                assert!(field.rect.min.x >= 0.0 && field.rect.max.x <= SIZE.0 as f32, "{language}: {all:?}");
            }
        }
    }
}

#[test]
fn a_page_comes_onto_the_desktop_with_the_enter_key() {
    let (folder, mut seen) = (folder("page"), Seen::new("en"));
    let mut window = Window::new(folder.clone());
    window.form.turn(Kind::Page);
    seen.draw(&mut window, Vec::new());
    seen.draw(&mut window, vec![Event::Key(Key::Enter)]);
    assert!(!window.is_done(), "there is no address yet");
    seen.draw(&mut window, vec![Event::Text("example.org/a".into())]);
    seen.draw(&mut window, vec![Event::Key(Key::Enter)]);
    assert!(window.is_done());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

    // It can be changed afterwards.
    let file = fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
    let mut window = Window::of(file);
    seen.draw(&mut window, Vec::new());
    assert_eq!((window.form.kind, window.form.to.as_str()), (Kind::Page, "https://example.org/a"));
    window.form.to = "https://example.org/b".into();
    seen.draw(&mut window, vec![Event::Key(Key::Enter)]);
    let mut all = fs::read_dir(&folder).unwrap();
    let text = fs::read_to_string(all.next().unwrap().unwrap().path()).unwrap();
    assert!(window.is_done() && all.next().is_none() && text.contains("https://example.org/b"), "{text}");
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_enter_key_takes_the_first_program_and_then_adds_it() {
    let (folder, mut seen) = (folder("program"), Seen::new("en"));
    fs::create_dir_all(folder.join("Desktop")).unwrap();
    let text = "[Desktop Entry]\nType=Application\nName=Web\nExec=sh\n";
    fs::write(folder.join("web.desktop"), text).unwrap();
    let program = Program::read(&folder.join("web.desktop"), &[]).unwrap();
    let mut window = Window::new(folder.join("Desktop"));
    seen.draw(&mut window, Vec::new());
    window.form.to = "we".into();
    let one = One { what: What::Program(Box::new(program)), title: "Web".into(), icon: Icon::Drawing(FOLDER) };
    window.list = ("program 26 we".into(), vec![one]);
    seen.draw(&mut window, vec![Event::Key(Key::Enter)]);
    assert!(!window.is_done() && window.form.name == "Web");
    seen.draw(&mut window, vec![Event::Key(Key::Enter)]);
    assert!(window.is_done() && folder.join("Desktop/web.desktop").exists());
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn another_kind_of_file_is_not_changed() {
    let (folder, mut seen) = (folder("other"), Seen::new("en"));
    fs::write(folder.join("a.txt"), "a").unwrap();
    let mut window = Window::of(folder.join("a.txt"));
    seen.draw(&mut window, Vec::new());
    assert!(window.is_done());
    fs::remove_dir_all(folder).unwrap();
}
