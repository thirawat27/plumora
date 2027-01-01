//! The screens as they were a moment ago, over everything. Somebody chooses a part of one, a window or all of it, draws on
//! it, and says where it goes.

use std::os::fd::BorrowedFd;

use alovira::input::Key;
use alovira::{Cursor, Rect, Sense, Ui, Vec2, rect, vec2};
use plumora_base::{Area, Bell, Heard};
use plumora_look::surface::{Keys, Layer, Look, ScreenId, WindowId};
use plumora_look::{Desktop, Field, Program};

use crate::area::{Grip, between, grip, moved, pulled};
use crate::bar::{self, Bar, Does, Stand, THICK, TOOLS, Tool, beside, by_number, ink};
use crate::draw::{LETTERS, Onto, draw};
use crate::frame;
use crate::marks::{Mark, Marks, Shape};
use crate::picture::Picture;
use crate::shot::{Shot, called, cover};
use crate::windows;

/// How far beside an edge it can be taken, in points.
const REACH: f32 = 7.0;
/// The least size of the squares that make something illegible, in points.
const SQUARE: f32 = 12.0;
/// What is shorter was only a click.
const SHORT: i32 = 4;

/// What somebody wants in the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Left,
    /// What the settings or the command say.
    Finish,
    Copy,
    Save,
    /// Everything anew, so many seconds later.
    Later(u32),
    Window(WindowId),
    /// A video instead, of what is chosen.
    Film,
}

struct Typed {
    /// Where it begins, above it.
    at: Vec2,
    color: [u8; 3],
    thick: f32,
    field: Field,
}

#[derive(Clone, Debug)]
enum Drag {
    /// Where it began.
    New((i32, i32)),
    Pull(Grip, (i32, i32), Area),
    /// What it is by now, and where it began.
    Draw(Mark, (i32, i32)),
}

pub struct View {
    shots: Vec<Shot>,
    /// The program that gets it.
    who: Option<String>,
    shows_windows: bool,
    /// The one that has the keys, and the part of it.
    used: usize,
    /// The screen that has the keyboard. It changes only between two drags, as both layers are made anew for it.
    keyed: usize,
    part: Option<Area>,
    stand: Stand,
    marks: Marks,
    drag: Option<Drag>,
    /// A text that is not finished.
    typed: Option<Typed>,
    end: Option<End>,
    /// So that the other screens hear of what happened on one.
    bell: Option<(Bell<()>, Heard<()>)>,
}

impl View {
    /// Begins with the screen that has this number.
    pub fn new(shots: Vec<Shot>, used: usize, who: Option<String>, shows_windows: bool) -> Self {
        let part = shots.get(used).filter(|shot| shot.is_window).map(|shot| shot.picture.all());
        let stand = Stand { is_asked: who.is_some(), thick: 1, ..Stand::default() };
        let bell = if shots.len() > 1 { plumora_base::bell().ok() } else { None };
        let (marks, drag, typed, end) = (Marks::default(), None, None, None);
        Self { shots, who, shows_windows, used, keyed: used, part, stand, marks, drag, typed, end, bell }
    }

    pub fn end(&self) -> End {
        self.end.unwrap_or(End::Left)
    }

    /// The picture, the part of it that somebody has chosen, and what was drawn there.
    pub fn chosen(&self) -> Option<(&Picture, Area, &[Mark])> {
        let shot = self.shots.get(self.used)?;
        Some((&shot.picture, self.part.unwrap_or(shot.picture.all()), self.marks.all()))
    }

    /// Of which screen somebody has chosen what.
    pub fn part(&self) -> Option<(ScreenId, Area)> {
        let shot = self.shots.get(self.used).filter(|shot| !shot.is_window)?;
        Some((shot.screen, self.part?))
    }

    fn show(&mut self, number: usize, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) {
        let all = ui.area();
        let shot = &mut self.shots[number];
        let place = frame::place(shot, all);
        let onto = Onto { start: place.min, scale: place.width() / shot.picture.size.0.max(1) as f32 };
        frame::image(ui, shot, place, all);
        let part = self.part.filter(|_| self.used == number);
        if let Some(part) = part {
            let clip = onto.area(part);
            ui.clipped(clip, |ui| {
                let new = match &self.drag {
                    Some(Drag::Draw(mark, _)) => Some(mark),
                    _ => None,
                };
                // As in the finished picture, nothing that is hidden lies over a line.
                let marks = || self.marks.all().iter().chain(new);
                let is_hidden = |mark: &&Mark| matches!(mark.shape, Shape::Hidden(_));
                marks().filter(is_hidden).for_each(|mark| draw(ui, mark, onto));
                marks().filter(|mark| !is_hidden(mark)).for_each(|mark| draw(ui, mark, onto));
            });
        }
        let is_choosing = part.is_none() && self.shows_windows;
        frame::dim(ui, all, part.map(|part| onto.area(part)));
        if is_choosing {
            let room = Rect::from_min_max(all.min + vec2(40.0, 60.0), all.max - vec2(40.0, bar::HIGH + 60.0));
            let used = layer.keys == Keys::Always;
            if let Some(window) = used.then(|| windows::show(ui, room, desktop)).flatten() {
                self.end = Some(End::Window(window));
            }
        } else {
            self.point(number, ui, all, onto);
        }
        let part = self.part.filter(|_| self.used == number);
        if let Some(part) = part {
            let has_grips = self.stand.tool == Tool::Choose;
            frame::edges(ui, onto.area(part), (part.width, part.height), has_grips);
        }
        if let (Some(Typed { at, field, .. }), true) = (&mut self.typed, self.used == number) {
            let at = onto.point(*at);
            let left = at.x.min(all.max.x - 268.0).max(8.0);
            let place = rect(left, (at.y - 4.0).min(all.max.y - 48.0), 260.0, 38.0);
            plumora_look::panel(ui, place.expand(3.0), 14.0);
            field.show(ui, place, desktop.words.say("Write a text"), desktop.words.is_from_right());
        }
        let is_bar_here = if self.part.is_some() { self.used == number } else { layer.keys == Keys::Always };
        // It would lie in the way of the pointer.
        if is_bar_here && !matches!(self.drag, Some(Drag::New(_) | Drag::Pull(..))) {
            self.show_bar(ui, all, part.map(|part| onto.area(part)), desktop);
        }
    }

    fn show_bar(&mut self, ui: &mut Ui, all: Rect, part: Option<Rect>, desktop: &Desktop) {
        let accent = ui.ctx.theme.accent;
        let (can_undo, can_redo) = (self.marks.can_undo(), self.marks.can_redo());
        self.stand = Stand { can_undo, can_redo, can_film: self.part().is_some(), ..self.stand };
        let bar = match part {
            Some(_) => Bar::drawing(desktop, accent, self.stand),
            None => Bar::choosing(desktop, !self.shows_windows, self.who.is_some()),
        };
        let size = bar.size(ui, all.width() - 16.0);
        let below = rect(all.center().x, all.max.y - 90.0, 0.0, 0.0);
        let place = beside(part.unwrap_or(below), size, all);
        if let Some(does) = bar.show(ui, place, desktop) {
            self.act(does);
        }
        let words = &desktop.words;
        let says = match &self.who {
            Some(who) => {
                let known = called(desktop, who);
                Some(words.fill("{program} wants a picture of the screen", &[("program", known)]))
            }
            None if part.is_some() => None,
            None if self.shows_windows => Some(words.say("Click a window").to_string()),
            None => Some(words.say("Drag over the part that you want").to_string()),
        };
        if let Some(says) = says {
            frame::say(ui, all, &says);
        }
    }

    /// Follows the pointer: over the part, its edges, and what is drawn.
    fn point(&mut self, number: usize, ui: &mut Ui, all: Rect, onto: Onto) {
        let id = ui.name("picture");
        let response = ui.interact(id, all, Sense::Drag);
        let Some(pointer) = response.pointer else { return };
        let shot = &self.shots[number];
        let size = (shot.picture.size.0.cast_signed(), shot.picture.size.1.cast_signed());
        let pixel = onto.pixel(pointer);
        let limits = vec2(size.0 as f32, size.1 as f32);
        let within = pixel.max(Vec2::ZERO).min(limits);
        let at = (pixel.x.round() as i32, pixel.y.round() as i32);
        let part = self.part.filter(|_| self.used == number);
        let reach = (REACH / onto.scale).ceil() as i32;
        let held = part.and_then(|part| grip(part, at, reach));
        let draws = self.stand.tool != Tool::Choose && part.is_some();
        if response.hovered || response.held {
            let grips = match &self.drag {
                Some(Drag::Pull(grip, ..)) => Some(*grip),
                _ => held,
            };
            ui.ctx.set_cursor(match grips {
                _ if self.stand.tool == Tool::Text && draws => Cursor::Text,
                Some(grip) if !draws => frame::cursor(grip),
                _ => Cursor::Crosshair,
            });
        }
        if response.pressed {
            self.write_down();
            self.drag = match (part, held) {
                (Some(part), _) if draws => {
                    let is_inside = onto.area(part).expand(REACH).contains(pointer);
                    if is_inside { self.begin(ui, number, within, onto) } else { None }
                }
                (Some(part), Some(grip)) => Some(Drag::Pull(grip, at, part)),
                _ => {
                    if self.used != number {
                        // Its lines belong to the other screen.
                        (self.used, self.marks, self.part) = (number, Marks::default(), None);
                    }
                    Some(Drag::New(at))
                }
            };
        } else if response.held || response.released {
            let picture = &self.shots[number].picture;
            match &mut self.drag {
                Some(Drag::New(from)) => {
                    let new = between(*from, at, size);
                    if new.width >= SHORT && new.height >= SHORT {
                        self.part = Some(new);
                    }
                }
                Some(Drag::Pull(grip, from, was)) => {
                    self.part = Some(pulled(*was, *grip, (at.0 - from.0, at.1 - from.1), size));
                }
                Some(Drag::Draw(mark, from)) => go_on(mark, *from, within, picture, onto.scale),
                None => {}
            }
        }
        if response.released
            && let Some(Drag::Draw(mark, _)) = self.drag.take()
        {
            self.marks.add(mark);
        }
        if response.released {
            self.keyed = self.used;
        }
        if (response.pressed || response.held || response.released)
            && let Some((bell, _)) = &self.bell
        {
            bell.send(());
        }
    }

    /// Something is drawn from here on.
    fn begin(&mut self, ui: &Ui, number: usize, at: Vec2, onto: Onto) -> Option<Drag> {
        let color = ink(self.stand.color, ui.ctx.theme.accent);
        let thick = THICK[self.stand.thick] / onto.scale;
        let shape = match self.stand.tool {
            Tool::Hide => {
                let start = (at.x as i32, at.y as i32);
                let none = between(start, start, start);
                Shape::Hidden(self.shots[number].picture.hidden(none, 1))
            }
            Tool::Text => {
                // The letters stand where the pointer is, and not below it.
                let start = at - vec2(0.0, 0.7 * thick * LETTERS);
                let mut field = Field::new(None, 200);
                field.begin(ui.ctx.time());
                self.typed = Some(Typed { at: start, color, thick, field });
                return None;
            }
            tool => tool.shape(at)?,
        };
        Some(Drag::Draw(Mark { shape, color, thick }, (at.x.round() as i32, at.y.round() as i32)))
    }

    /// Finishes the text that somebody has typed.
    fn write_down(&mut self) {
        let Some(Typed { at, color, thick, field }) = self.typed.take() else { return };
        self.marks.add(Mark { shape: Shape::Text(at, field.text().trim().to_string()), color, thick });
    }

    fn act(&mut self, does: Does) {
        self.write_down();
        match does {
            Does::Tool(tool) => self.stand.tool = tool,
            Does::Color(color) => self.stand.color = color,
            Does::Thick(thick) => self.stand.thick = thick,
            Does::Undo => self.marks.undo(),
            Does::Redo => self.marks.redo(),
            Does::Part => self.shows_windows = false,
            Does::Windows => self.shows_windows = true,
            Does::Whole => self.part = self.shots.get(self.used).map(|shot| shot.picture.all()),
            Does::Copy => self.end = Some(End::Copy),
            Does::Save => self.end = Some(End::Save),
            Does::Finish => self.end = Some(End::Finish),
            Does::Leave => self.end = Some(End::Left),
            Does::Film => self.end = Some(End::Film),
            Does::Later(seconds) => self.end = Some(End::Later(seconds)),
            // Only for the screen itself.
            Does::Clear | Does::Fade | Does::Use | Does::Fold | Does::Move => {}
        }
    }

    fn follow_keys(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        let number = desktop.number.take();
        if self.typed.is_some() {
            if ui.ctx.input.take_key(Key::Enter) {
                self.write_down();
            } else if ui.ctx.input.take_key(Key::Escape) {
                self.typed = None;
            }
            return;
        }
        let input = &mut ui.ctx.input;
        let (is_large, is_size) = (input.modifiers.ctrl, input.modifiers.shift);
        if input.take_key(Key::Escape) {
            return self.act(Does::Leave);
        }
        // Before a window is chosen the arrows and Enter are for those.
        let is_choosing = self.shows_windows && self.part.is_none();
        if !is_choosing && input.take_key(Key::Enter) {
            return self.act(Does::Finish);
        }
        let mut does = None;
        for (letter, then) in [('c', Does::Copy), ('s', Does::Save), ('y', Does::Redo)] {
            if input.take_shortcut(letter) {
                does = Some(then);
            }
        }
        if input.take_shortcut('z') {
            does = Some(if is_size { Does::Redo } else { Does::Undo });
        }
        if let Some(tool) = by_number(&TOOLS, input, number).filter(|_| self.part.is_some()) {
            does = Some(Does::Tool(tool));
        }
        if let Some(does) = does.filter(|does| !self.stand.is_asked || !matches!(does, Does::Copy | Does::Save)) {
            self.act(does);
        }
        let Some(part) = self.part else { return };
        let Some(shot) = self.shots.get(self.used) else { return };
        let size = (shot.picture.size.0.cast_signed(), shot.picture.size.1.cast_signed());
        let step = if is_large { 10 } else { 1 };
        let mut part = part;
        for (key, x, y) in [(Key::Left, -1, 0), (Key::Right, 1, 0), (Key::Up, 0, -1), (Key::Down, 0, 1)] {
            while ui.ctx.input.take_key(key) {
                let by = (x * step, y * step);
                let edges = Grip { right: true, bottom: true, ..Grip::default() };
                part = if is_size { pulled(part, edges, by, size) } else { moved(part, by, size) };
                self.part = Some(part);
            }
        }
    }
}

/// The pointer is here now.
fn go_on(mark: &mut Mark, from: (i32, i32), at: Vec2, picture: &Picture, points: f32) {
    match &mut mark.shape {
        Shape::Hidden(hidden) => {
            let size = (picture.size.0.cast_signed(), picture.size.1.cast_signed());
            let area = between(from, (at.x.round() as i32, at.y.round() as i32), size);
            if area != hidden.area {
                *hidden = picture.hidden(area, (SQUARE / points).ceil() as i32);
            }
        }
        shape => shape.go_on(at),
    }
}

impl Program for View {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let is_there = |shot: &&Shot| desktop.screens.iter().any(|screen| screen.id == shot.screen);
        let keyed = self.shots.get(self.keyed).map(|shot| shot.screen);
        self.shots.iter().filter(is_there).map(|shot| cover(shot.screen, keyed == Some(shot.screen))).collect()
    }

    fn follows_windows(&self) -> bool {
        true
    }

    fn shows_windows(&self, _: &Desktop) -> bool {
        self.shows_windows && self.part.is_none()
    }

    fn is_done(&self) -> bool {
        self.end.is_some()
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.bell.as_ref().map(|(_, heard)| heard.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.bell.as_mut().is_some_and(|(_, heard)| !heard.take().is_empty())
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if layer.keys == Keys::Always {
            self.follow_keys(ui, desktop);
        }
        if let Some(number) = self.shots.iter().position(|shot| shot.screen == layer.screen) {
            self.show(number, layer, ui, desktop);
        }
        Look::default()
    }
}
