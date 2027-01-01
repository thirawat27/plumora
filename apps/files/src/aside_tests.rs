use std::fs;
use std::time::{Duration, Instant};

use alovira::context::Viewport;
use alovira::text::TextEngine;
use alovira::{Context, Rect, Ui, vec2};
use plumora_look::words::{Language, Words};
use plumora_look::{Desktop, Program};

use super::wide_in;
use crate::does::Does;
use crate::drives::Distant;
use crate::state::Files;
use crate::testing::Disk;

struct Window {
    ctx: Context,
    /// What a screen reader hears of the last picture.
    told: Vec<(String, Rect)>,
    files: Files,
    desktop: Desktop,
    wide: f32,
    time: f64,
}

impl Window {
    fn new(disk: &Disk, language: &str) -> Self {
        let mut desktop = Desktop::new(&[]);
        desktop.words = Words::of(Language::from_locale(language));
        let mut ctx = Context::new(TextEngine::new());
        ctx.set_accessibility(true);
        let files = Files::new(vec![disk.0.clone()], &[], Vec::new()).unwrap();
        Self { ctx, told: Vec::new(), files, desktop, wide: 960.0, time: 0.0 }
    }

    fn draw(&mut self, key: Option<u8>) {
        self.time += 0.05;
        self.desktop.function = key;
        let (files, desktop, told) = (&mut self.files, &mut self.desktop, &mut self.told);
        self.ctx.run(Viewport::new(vec2(self.wide, 640.0), 1.0), self.time, Vec::new(), |ctx| {
            Ui::root(ctx, |ui| files.draw_window(ui, desktop));
            *told = ctx.access_nodes().iter().map(|node| (node.name.clone(), node.rect)).collect();
        });
    }

    fn at(&self, text: &str) -> Option<Rect> {
        self.told.iter().find(|(name, _)| name.contains(text)).map(|(_, place)| *place)
    }

    fn wait(&mut self, text: &str) -> Rect {
        let begun = Instant::now();
        loop {
            self.draw(None);
            if let Some(place) = self.at(text) {
                return place;
            }
            assert!(begun.elapsed() < Duration::from_secs(10), "{text:?} never came: {:?}", self.told);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn the_files_keep_enough_room() {
    assert_eq!((wide_in(559.0), wide_in(560.0)), (None, Some(240.0)));
    assert_eq!((wide_in(750.0), wide_in(3000.0)), (Some(280.0), Some(480.0)));
}

#[test]
fn what_is_chosen_is_shown_at_the_end() {
    let disk = Disk::new("aside");
    fs::write(disk.path("a.txt"), "the first words").unwrap();
    fs::create_dir(disk.path("b")).unwrap();
    fs::write(disk.path("b/inner"), "").unwrap();
    for language in ["en", "ar"] {
        fs::write(disk.path("a.txt"), "the first words").unwrap();
        let mut window = Window::new(&disk, language);
        let list = window.wait("a.txt");
        window.files.pane().chosen.only("a.txt".as_ref());
        window.draw(None);
        assert!(window.at("the first words").is_none() && window.files.aside.is_none());
        window.draw(Some(7));
        let inside = window.wait("the first words");
        assert_eq!(inside.min.x > 600.0, language == "en", "{inside:?}");
        assert_eq!(inside.max.x < 360.0, language == "ar", "{inside:?}");
        assert!(!inside.intersects(list));
        // It follows the file, and what is chosen.
        fs::write(disk.path("a.txt"), "other words by now").unwrap();
        window.wait("other words by now");
        window.files.pane().chosen.only("b".as_ref());
        window.wait("inner");
        assert!(window.at("other words").is_none());
        window.files.pane().chosen.set(["a.txt".into(), "b".into()]);
        window.draw(None);
        assert!(window.files.aside.is_none() && window.at("inner").is_none());
        window.draw(Some(7));
        assert!(!window.files.view.has_preview);
    }
}

#[test]
fn it_goes_out_of_the_way() {
    let disk = Disk::new("aside-room");
    fs::write(disk.path("a.txt"), "the first words").unwrap();
    let mut window = Window::new(&disk, "en");
    window.wait("a.txt");
    window.files.pane().chosen.only("a.txt".as_ref());
    window.draw(Some(7));
    window.wait("the first words");
    window.wide = 600.0;
    window.draw(None);
    window.draw(None);
    assert!(window.at("the first words").is_none() && window.at("Preview beside").is_none());
    assert!(window.files.view.has_preview && window.files.notice.is_none());
    window.wide = 960.0;
    window.wait("the first words");
    window.files.does(Does::TwoSides, window.time, &mut window.desktop);
    window.draw(None);
    window.draw(None);
    assert!(window.at("the first words").is_none() && window.files.aside.is_none());
    // Whoever turns it on there hears why nothing comes.
    window.draw(Some(7));
    assert!(!window.files.view.has_preview && window.files.notice.is_none());
    window.draw(Some(7));
    assert!(window.files.view.has_preview && window.files.notice.is_some());
}

#[test]
fn nothing_is_read_from_another_computer_by_itself() {
    let disk = Disk::new("aside-distant");
    fs::write(disk.path("a.txt"), "the first words").unwrap();
    let mut window = Window::new(&disk, "en");
    window.wait("a.txt");
    let files = &mut window.files;
    files.pane().chosen.only("a.txt".as_ref());
    let is_read = |files: &Files| files.aside.as_ref().map(|aside| aside.preview.is_some());
    files.world.distant = vec![Distant { name: "x".into(), place: disk.0.clone() }];
    files.follow_chosen(1.0);
    files.follow_chosen(2.0);
    assert_eq!(is_read(files), Some(false));
    files.world.distant.clear();
    files.follow_chosen(3.0);
    assert_eq!(is_read(files), Some(true));
    // And here only when somebody stays there.
    files.aside = None;
    files.follow_chosen(4.0);
    assert_eq!(is_read(files), Some(false));
}
