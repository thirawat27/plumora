//! The window: the pages at its side, and the open one.

use alovira::{Rect, Scroll, Ui, vec2};
use plumora_look::link::{Act, State, Topic};
use plumora_look::surface::{Look, OwnWindow};
use plumora_look::{Desktop, Program};

use crate::here::{Computer, Here};
use crate::pages::{PAGES, called};
use crate::side::{self, Side};

/// The name of its .desktop file.
const NAME: &str = "plumora-settings";
const SIDE: f32 = 228.0;
const AROUND: f32 = 16.0;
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
        Some(OwnWindow { program: NAME, title, size: (920, 560), least: (560, 360) })
    }

    fn topics(&self) -> &[Topic] {
        &[Topic::Page, Topic::Network, Topic::Sound, Topic::Power, Topic::Screen]
    }

    fn hear(&mut self, state: State) {
        match state {
            State::Page(page) => {
                self.page = called(&page).unwrap_or(self.page);
                self.is_called = true;
            }
            other => self.computer.hear(other),
        }
    }

    fn draw_window(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if std::mem::take(&mut self.is_called) {
            desktop.act(Act::Raise(NAME.into()));
        }
        let whole = ui.area();
        let ground = ui.ctx.theme.color(&plumora_look::GROUND);
        ui.painter().fill(whole, 0.0, ground);
        let is_mirrored = desktop.words.is_from_right();
        let inner = whole.shrink(AROUND);
        let (side, page) = if is_mirrored {
            let line = inner.max.x - SIDE;
            (
                Rect::from_min_max(vec2(line, inner.min.y), inner.max),
                Rect::from_min_max(inner.min, vec2(line - AROUND, inner.max.y)),
            )
        } else {
            let line = inner.min.x + SIDE;
            (
                Rect::from_min_max(inner.min, vec2(line, inner.max.y)),
                Rect::from_min_max(vec2(line + AROUND, inner.min.y), inner.max),
            )
        };
        let name = ui.name("side");
        let chosen = ui.at(name, side, |ui| side::show(ui, &mut self.side, self.page, desktop)).inner;
        if let Some((page, mark)) = chosen {
            (self.page, self.mark) = (page, mark);
        }
        let Self { page: open, computer, mark, .. } = self;
        let page_of = &PAGES[*open];
        let wide = page.width().min(WIDEST);
        let left = page.min.x + 0.5 * (page.width() - wide);
        let page = Rect::from_min_max(vec2(left, page.min.y), vec2(left + wide, page.max.y));
        let name = ui.name(("page", *open));
        ui.at(name, page, |ui| {
            let mut here = Here { desktop, computer, mark: *mark, is_mirrored, is_first: true };
            let title = here.say(page_of.title);
            here.title(ui, &title);
            Scroll::vertical().show(ui, |ui| {
                (page_of.draw)(ui, &mut here);
                ui.space(AROUND);
            });
        });
        let all = plumora_look::surface::Area::new(0, 0, whole.width() as i32, whole.height() as i32);
        Look { input: None, blurred: vec![all] }
    }
}
