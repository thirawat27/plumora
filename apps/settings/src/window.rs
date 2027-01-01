//! The window: the pages at its side, and the open one.

use alovira::{Rect, Ui, vec2};
use plumora_look::link::{Act, State, Topic};
use plumora_look::surface::OwnWindow;
use plumora_look::{Buttons, Desktop, Program, ground, rolls, turn};

use crate::here::{Computer, Here, Scan};
use crate::pages::{PAGES, called};
use crate::side::{self, Side};

/// The name of its .desktop file.
const NAME: &str = "plumora-settings";
const SIDE: f32 = 208.0;
const AROUND: f32 = 20.0;
/// Around the ground on which the list lies.
const INSET: f32 = 10.0;
/// Between the list and the page, where its ground ends.
const BESIDE: f32 = 14.0;
/// How far below its buttons the list begins, if they are above it.
const BELOW: f32 = 54.0;
const PAGE: f32 = 18.0;
/// Where a page begins, below its title.
const TOP: f32 = 70.0;
/// Wider lines are hard to follow with the eyes.
const WIDEST: f32 = 760.0;

pub struct Control {
    page: usize,
    side: Side,
    computer: Computer,
    /// The row that somebody has looked for.
    mark: Option<&'static str>,
    is_called: bool,
}

impl Control {
    pub fn new(page: &str) -> Self {
        let page = called(page).unwrap_or_default();
        Self { page, side: Side::default(), computer: Computer::default(), mark: None, is_called: false }
    }
}

impl Program for Control {
    fn window(&self, desktop: &Desktop) -> Option<OwnWindow> {
        let title = desktop.words.say(PAGES[self.page].title).to_string();
        Some(OwnWindow { program: NAME, title, size: (920, 620), least: (600, 360) })
    }

    fn topics(&self) -> &[Topic] {
        &[
            Topic::Page,
            Topic::Network,
            Topic::Bluetooth,
            Topic::Sound,
            Topic::Power,
            Topic::Screen,
            Topic::NoticeStand,
            Topic::Ways,
            Topic::Usage,
            Topic::Accounts,
            Topic::Crashes,
            Topic::Spent,
            Topic::Camera,
            Topic::Airplane,
        ]
    }

    fn hear(&mut self, state: State, _: &mut Desktop) {
        match state {
            State::Page(page) => {
                self.page = called(&page).unwrap_or(self.page);
                self.is_called = true;
            }
            other => self.computer.hear(other),
        }
    }

    fn wants_keys(&self) -> bool {
        self.computer.keys.is_some()
    }

    fn keys(&mut self, keys: &str) {
        if let Some(asked) = &mut self.computer.keys {
            asked.keys = Some(keys.into());
        }
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        if std::mem::take(&mut self.is_called) {
            desktop.act(Act::Raise(NAME.into()));
        }
        let whole = ui.area();
        let is_mirrored = desktop.words.is_from_right();
        // A place that is told from the side at which the lines begin.
        let part = |from: f32, to: f32, top: f32, bottom: f32| {
            let (left, right) = if is_mirrored {
                (whole.max.x - to, whole.max.x - from)
            } else {
                (whole.min.x + from, whole.min.x + to)
            };
            Rect::from_min_max(vec2(left, whole.min.y + top), vec2(right, whole.max.y - bottom))
        };
        let line = AROUND + SIDE + BESIDE;
        let room = Buttons::of(&desktop.settings, &desktop.words).room();
        let (start, end) = if is_mirrored { (room.1, room.0) } else { room };
        ground(ui, part(INSET, line - BESIDE + INSET, INSET, INSET));
        let name = ui.name("side");
        let side = part(AROUND, AROUND + SIDE, if start > 0.0 { BELOW } else { AROUND }, INSET + 4.0);
        let chosen = ui.at(name, side, |ui| side::show(ui, &mut self.side, self.page, desktop)).inner;
        if let Some((page, mark)) = chosen {
            (self.page, self.mark) = (page, mark);
            self.computer.keys = None;
            // The camera goes off with its page.
            self.computer.scan = Scan::No;
            // It looks at every process, and is for pages that are open.
            (self.computer.busy, self.computer.ending) = (None, None);
        }
        let Self { page: open, computer, mark, .. } = self;
        let page_of = &PAGES[*open];
        let room = whole.width() - line - 2.0 * PAGE;
        let wide = room.min(WIDEST);
        let from = line + PAGE + 0.5 * (room - wide);
        let mut here = Here { desktop, computer, mark: *mark, is_mirrored, is_first: true };
        let title = here.say(page_of.title);
        let name = ui.name("title");
        let open = *open;
        ui.at(name, part(from, whole.width() - end, 16.0, 0.0), |ui| {
            turn(ui, "turn", open, |ui| here.title(ui, &title))
        });
        let name = ui.name(("page", open));
        turn(ui, "turn", open, |ui| {
            // The corners of the window are round, and the bar ends before them.
            let (area, scroll) = rolls(part(from, from + wide, TOP, INSET), PAGE);
            ui.at(name, area, |ui| {
                scroll.show(ui, |ui| {
                    (page_of.draw)(ui, &mut here);
                    ui.space(AROUND - INSET);
                });
            });
        });
    }
}
