//! A field and a list in the middle of the screen, for something that is quickly done: to run a command, or to take
//! something again that was copied before.

mod clips;
mod commands;
mod view;

use std::time::Instant;

use alovira::input::Key;
use alovira::{Rect, Ui};
use plumora_look::link::{Act, Clip, ClipAct, State};
use plumora_look::programs::run_line;
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::words::to_say;
use plumora_look::{Desktop, Field, panel};

use commands::Commands;
use view::{Row, Sheet};

pub const NAME: &str = "plumora-quick";

pub enum Kind {
    /// What was typed is given to a shell. It is not written down anywhere, because there can be a password in it.
    Run(Commands),
    Clips,
}

#[derive(Default)]
pub struct Quick {
    open: Option<Open>,
    clips: Vec<Clip>,
    closed: Option<Instant>,
}

struct Open {
    screen: ScreenId,
    kind: Kind,
    field: Field,
    marked: usize,
    rolled: f32,
    is_begun: bool,
    /// Why nothing came of it.
    why: Option<String>,
}

/// What the keys want.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    Up(usize),
    Down(usize),
    Choose,
    Terminal,
    Forget,
    Leave,
}

impl Quick {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn closed(&self) -> Option<Instant> {
        self.closed
    }

    pub fn close(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }

    pub fn hear(&mut self, state: State) {
        if let State::Clips(clips) = state {
            self.clips = clips;
        }
    }

    /// By the word of a key, as in `alt+f2 = ask run`. The same key closes it. Says whether it is open then.
    pub fn ask(&mut self, what: &str, desktop: &Desktop) -> bool {
        let kind = match what {
            "run" => Kind::Run(Commands::read()),
            "clips" => Kind::Clips,
            _ => return false,
        };
        let is_same = |open: &Open| std::mem::discriminant(&open.kind) == std::mem::discriminant(&kind);
        if self.open.as_ref().is_some_and(is_same) {
            self.close();
            return false;
        }
        self.open = Some(Open {
            screen: desktop.used_screen().map(|screen| screen.id).unwrap_or_default(),
            field: Field::new(None, if what == "run" { 4000 } else { 200 }),
            kind,
            marked: 0,
            rolled: 0.0,
            is_begun: false,
            why: None,
        });
        true
    }

    pub fn layers(&self) -> Vec<Layer> {
        let layer = |open: &Open| Layer {
            name: NAME,
            screen: open.screen,
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: Keys::Always,
        };
        self.open.iter().map(layer).collect()
    }

    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let Some(open) = &mut self.open else { return Look { input: Some(Vec::new()), blurred: Vec::new() } };
        let all = ui.area();
        let (is_done, place) = open.show(ui, all, &self.clips, desktop);
        let input = &ui.ctx.input;
        let is_outside =
            (input.pressed || input.secondary_clicked) && input.pointer.is_some_and(|pointer| !place.contains(pointer));
        if is_done || is_outside {
            self.close();
        }
        Look { input: Some(vec![area(all)]), blurred: area(place).rounded(view::CORNERS as i32) }
    }
}

impl Open {
    /// Says whether that was all, and where the panel is.
    fn show(&mut self, ui: &mut Ui, all: Rect, clips: &[Clip], desktop: &mut Desktop) -> (bool, Rect) {
        if !std::mem::replace(&mut self.is_begun, true) {
            self.field.begin(ui.ctx.time());
        }
        let before = self.field.text().to_string();
        let mut keys = take_keys(ui, before.is_empty());
        let rows = self.rows(clips, desktop);
        let (hint, foot) = match self.kind {
            Kind::Run(_) => (to_say("Type a command"), to_say("Enter runs it, and Tab runs it in a terminal")),
            Kind::Clips => {
                (to_say("Search what you have copied"), to_say("Enter takes it again, to paste it. Delete forgets it"))
            }
        };
        let sheet = Sheet::new(all, rows.len(), desktop.words.is_from_right());
        panel(ui, sheet.panel, view::CORNERS);
        self.field.show(ui, sheet.search(), desktop.words.say(hint), sheet.is_mirrored);
        self.marked = self.marked.min(rows.len().saturating_sub(1));
        if let Some(row) = view::show_rows(ui, &sheet, &rows, (self.marked, &mut self.rolled), desktop) {
            self.marked = row;
            keys.push(Wanted::Choose);
        }
        if rows.is_empty() {
            let text = match self.kind {
                Kind::Clips if before.is_empty() => to_say("Nothing is copied yet"),
                Kind::Run(_) if before.trim().is_empty() => "",
                Kind::Run(_) => to_say("There is no such command"),
                Kind::Clips => to_say("Nothing found"),
            };
            view::show_nothing(ui, &sheet, desktop.words.say(text));
        }
        view::show_foot(ui, &sheet, self.why.as_deref().unwrap_or_else(|| desktop.words.say(foot)), self.why.is_some());
        let mut is_done = false;
        for key in keys {
            ui.ctx.request_repaint();
            let last = rows.len().saturating_sub(1);
            match key {
                Wanted::Up(by) => self.marked = self.marked.saturating_sub(by),
                Wanted::Down(by) => self.marked = (self.marked + by).min(last),
                Wanted::Leave => is_done = true,
                Wanted::Choose | Wanted::Terminal | Wanted::Forget => {
                    is_done |= rows.get(self.marked).is_some_and(|row| self.act(key, row, desktop));
                }
            }
            self.rolled = sheet.roll_to(self.marked, self.rolled);
        }
        if self.field.text() != before {
            (self.marked, self.rolled, self.why) = (0, 0.0, None);
            ui.ctx.request_repaint();
        }
        (is_done, sheet.panel)
    }

    fn rows(&mut self, clips: &[Clip], desktop: &Desktop) -> Vec<Row> {
        match &mut self.kind {
            Kind::Run(commands) => commands.rows(self.field.text().trim(), &desktop.words),
            Kind::Clips => clips::rows(clips, self.field.text(), &desktop.words),
        }
    }

    /// Says whether that was all.
    fn act(&mut self, wanted: Wanted, row: &Row, desktop: &mut Desktop) -> bool {
        match (&self.kind, wanted) {
            (Kind::Run(_), Wanted::Choose | Wanted::Terminal) => {
                match run_line(&row.title, wanted == Wanted::Terminal) {
                    Ok(()) => true,
                    Err(error) => {
                        // Nothing of the line goes into the log.
                        self.why = Some(error.to_string());
                        false
                    }
                }
            }
            (Kind::Clips, Wanted::Choose) if row.can => desktop.act(Act::Clip(ClipAct::Take(row.number))),
            (Kind::Clips, Wanted::Forget) => {
                desktop.act(Act::Clip(ClipAct::Forget(row.number)));
                false
            }
            _ => false,
        }
    }
}

/// Takes the keys of the list before the field sees them.
fn take_keys(ui: &mut Ui, is_empty: bool) -> Vec<Wanted> {
    let mut wanted = Vec::new();
    for key in ui.ctx.input.take_keys() {
        wanted.push(match key {
            Key::Up => Wanted::Up(1),
            Key::Down => Wanted::Down(1),
            Key::PageUp => Wanted::Up(view::MOST),
            Key::PageDown => Wanted::Down(view::MOST),
            Key::Enter => Wanted::Choose,
            Key::Tab => Wanted::Terminal,
            Key::Escape => Wanted::Leave,
            // In a text it takes away a letter.
            Key::Delete if is_empty => Wanted::Forget,
            other => {
                ui.ctx.input.apply(&alovira::input::Event::Key(other), 0.0);
                continue;
            }
        });
    }
    wanted
}

fn area(place: Rect) -> Area {
    let (x, y) = (place.min.x.round(), place.min.y.round());
    Area::new(x as i32, y as i32, (place.max.x.round() - x) as i32, (place.max.y.round() - y) as i32)
}
