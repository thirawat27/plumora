//! Drawing on the screen itself, while everything below it goes on: for a video or for people who look at it. The marks are
//! on one layer and the tools on another one. Only that has the keyboard, and it can give it away without the marks
//! being gone for a moment.

use std::os::fd::BorrowedFd;
use std::time::Instant;

use alovira::input::Key;
use alovira::{Color, Corners, Cursor, Icon, Mask, Outline, Rect, Sense, Ui, Vec2, icons, rect, vec2};
use plumora_base::{Area, Bell, Heard};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::words::to_say;
use plumora_look::{Desktop, Program, panel, rise, told};

use crate::bar::{
    self, BETWEEN, Bar, Does, HIGH, Item, ONE, PAD, Stand, THICK, Tool, by_number, ink, item, show_tip, with_keys,
};
use crate::draw::{Onto, color, draw};
use crate::ink::Ink;
use crate::marks::Mark;

const MARKS: &str = "plumora-draw";
const TOOLS: &str = "plumora-draw-tools";

/// The key of each is its number here.
const ALL: [(Tool, Icon, &str); 7] = [
    (Tool::Pen, icons::PEN, to_say("Pen")),
    (Tool::Marker, icons::HIGHLIGHTER, to_say("Marker")),
    (Tool::Line, icons::MINUS, to_say("Line")),
    (Tool::Arrow, icons::ARROW_UP_RIGHT, to_say("Arrow")),
    (Tool::Box, icons::SQUARE, to_say("Box")),
    (Tool::Ellipse, icons::CIRCLE, to_say("Circle")),
    (Tool::Light, icons::FLASHLIGHT, to_say("Light around the pointer")),
];
/// Red can be seen on most of what is on a screen.
const RED: usize = 1;
/// How far the light reaches with each thickness, and how dark it is beside it.
const LIGHT: [f32; 3] = [80.0, 130.0, 210.0];
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.62);
/// Between the bar and the edge of the screen, where the bar of the desktop may be.
const AWAY: f32 = 72.0;
/// It always stays so far away from the edge.
const LEAST: f32 = 8.0;
/// How far the arrow keys move it.
const STEP: f32 = 32.0;
/// From the end of the bar to the middle of the button that folds it. Only the one that closes it comes after it.
const FOLDS: f32 = PAD + ONE + BETWEEN + 0.5 * ONE;

pub struct Live {
    screen: ScreenId,
    stand: Stand,
    ink: Ink,
    drag: Option<Mark>,
    /// The layer with the marks does not hear the keys.
    is_even: bool,
    /// Where the pointer was last.
    pointer: Option<Vec2>,
    /// The clicks go to the programs.
    is_used: bool,
    is_folded: bool,
    /// Where the button that folds the bar is, or nothing as long as nobody has moved it.
    spot: Option<Vec2>,
    /// The same as it was seen last.
    seen: Vec2,
    /// From the spot to where somebody holds the bar, and whether it has moved.
    pull: Option<(Vec2, bool)>,
    is_done: bool,
    /// What the other layer knows.
    told: Option<(Stand, bool)>,
    bell: (Bell<()>, Heard<()>),
}

impl Live {
    pub fn new(screen: ScreenId) -> Result<Self, String> {
        let bell = plumora_base::bell().map_err(|error| error.to_string())?;
        let stand = Stand { tool: Tool::Pen, color: RED, thick: 1, ..Stand::default() };
        Ok(Self {
            screen,
            stand,
            ink: Ink::default(),
            drag: None,
            is_even: false,
            pointer: None,
            is_used: false,
            is_folded: false,
            spot: None,
            seen: Vec2::ZERO,
            pull: None,
            is_done: false,
            told: None,
            bell,
        })
    }

    fn act(&mut self, does: Does, now: Instant) {
        match does {
            Does::Tool(tool) => self.stand.tool = tool,
            Does::Color(color) => self.stand.color = color,
            Does::Thick(thick) => self.stand.thick = thick,
            Does::Undo => self.ink.undo(now),
            Does::Redo => self.ink.redo(now),
            Does::Clear => self.ink.clear(),
            Does::Fade => self.ink.set_fades(!self.ink.fades(), now),
            Does::Use => (self.is_used, self.drag) = (!self.is_used, None),
            Does::Fold => (self.is_folded, self.spot) = (!self.is_folded, Some(self.seen)),
            // First only what is begun.
            Does::Leave => self.is_done = self.drag.take().is_none(),
            // Only for a picture.
            Does::Copy
            | Does::Save
            | Does::Finish
            | Does::Part
            | Does::Windows
            | Does::Whole
            | Does::Later(_)
            | Does::Film
            | Does::Move => {}
        }
        self.bell.0.send(());
    }

    /// Lets the other layer know when it has to look different.
    fn tell(&mut self) {
        (self.stand.can_undo, self.stand.can_redo) = (self.ink.can_undo(), self.ink.can_redo());
        let now = Some((self.stand, self.is_even));
        if self.told != now {
            self.told = now;
            self.bell.0.send(());
        }
    }

    fn draw_marks(&mut self, ui: &mut Ui, now: Instant) {
        let all = ui.area();
        if !self.is_used {
            self.point(ui, all, now);
        }
        self.show_light(ui, all);
        if let Some(wait) = self.ink.pass(now) {
            if wait.is_zero() { ui.ctx.request_repaint() } else { ui.ctx.request_repaint_after(wait) }
        }
        let onto = Onto { start: Vec2::ZERO, scale: 1.0 };
        self.ink.shown(now).for_each(|mark| draw(ui, &mark, onto));
        if let Some(mark) = &self.drag {
            draw(ui, mark, onto);
        }
    }

    /// Follows the pointer, and draws with it.
    fn point(&mut self, ui: &mut Ui, all: Rect, now: Instant) {
        let id = ui.name("screen");
        let response = ui.interact(id, all, Sense::Drag);
        let Some(pointer) = response.pointer else { return };
        self.pointer = Some(pointer);
        if (response.hovered || response.held) && self.stand.tool != Tool::Light {
            ui.ctx.set_cursor(Cursor::Crosshair);
        }
        if response.pressed {
            let (color, thick) = (ink(self.stand.color, ui.ctx.theme.accent), THICK[self.stand.thick]);
            self.drag = self.stand.tool.shape(pointer).map(|shape| Mark { shape, color, thick });
        } else if (response.held || response.released)
            && let Some(mark) = &mut self.drag
        {
            let at = if self.is_even { mark.shape.even(pointer) } else { pointer };
            mark.shape.go_on(at);
        }
        if response.released
            && let Some(mark) = self.drag.take()
        {
            self.ink.add(mark, now);
        }
    }

    /// Everything but a round part around the pointer is dark.
    fn show_light(&self, ui: &mut Ui, all: Rect) {
        let is_on = self.stand.tool == Tool::Light && !self.is_used && self.pointer.is_some();
        let (id, wide) = (ui.name("light"), ui.name("how far it reaches"));
        let there = ui.ctx.animate(id, f32::from(u8::from(is_on)), alovira::Motion::SMOOTH).clamp(0.0, 1.0);
        let reach = ui.ctx.animate(wide, LIGHT[self.stand.thick], alovira::Motion::SMOOTH);
        let Some(pointer) = self.pointer.filter(|_| there > 0.0) else { return };
        let light = Rect::from_center_size(pointer, Vec2::splat(2.0 * reach));
        let around = Mask::outside(Outline::new(light, Corners::Capsule));
        ui.masked(around, |ui| ui.painter().fill(all, Corners::Sharp, DIM.fade(there)));
    }

    fn follow_keys(&mut self, ui: &mut Ui, desktop: &mut Desktop, now: Instant) {
        let number = desktop.number.take();
        let input = &mut ui.ctx.input;
        self.is_even = input.modifiers.shift;
        let mut does = None;
        if input.take_key(Key::Escape) {
            does = Some(Does::Leave);
        }
        if input.take_shortcut('y') {
            does = Some(Does::Redo);
        }
        if input.take_shortcut('z') {
            does = Some(if self.is_even { Does::Redo } else { Does::Undo });
        }
        if input.take_key(Key::Delete) || input.take_key(Key::Backspace) {
            does = Some(Does::Clear);
        }
        if let Some(tool) = by_number(&ALL, input, number) {
            does = Some(Does::Tool(tool));
        }
        if let Some(does) = does {
            self.act(does, now);
        }
        for (key, x, y) in [(Key::Left, -1.0, 0.0), (Key::Right, 1.0, 0.0), (Key::Up, 0.0, -1.0), (Key::Down, 0.0, 1.0)]
        {
            while ui.ctx.input.modifiers.ctrl && ui.ctx.input.take_key(key) {
                self.spot = Some(self.seen + vec2(x, y) * STEP);
                // It stays within the screen, and goes on from there.
                self.seen = self.spot.unwrap_or_default();
            }
        }
    }

    fn bar(&self, desktop: &Desktop, accent: Color) -> Bar {
        let words = &desktop.words;
        let icon = |does, icon, name| item(does, bar::Look::Icon(icon), words.say(name));
        let clear = Item {
            is_off: self.ink.is_empty(),
            ..with_keys(desktop, Does::Clear, icons::TRASH, to_say("Take all marks away"), "Delete")
        };
        let ends = vec![
            icon(Does::Fold, icons::COLLAPSE, to_say("Make the tools small")),
            if self.is_used {
                icon(Does::Leave, Icon::Close, to_say("End drawing"))
            } else {
                with_keys(desktop, Does::Leave, Icon::Close, to_say("End drawing"), "Esc")
            },
        ];
        if self.is_used {
            let back = bar::Look::Both(icons::PEN, words.say("Draw again").to_string());
            return Bar(vec![
                vec![item(Does::Move, bar::Look::Grip, ""), item(Does::Use, back, "")],
                vec![clear],
                ends,
            ]);
        }
        let stand = Stand { can_undo: self.ink.can_undo(), can_redo: self.ink.can_redo(), ..self.stand };
        let mut all = Bar::tools(desktop, &ALL, accent, stand);
        if let Some(tools) = all.first_mut() {
            tools.insert(0, item(Does::Move, bar::Look::Grip, ""));
        }
        if let Some(back) = all.last_mut() {
            back.push(clear);
        }
        let fades = icon(Does::Fade, icons::HOURGLASS, to_say("Marks go away by themselves"));
        let uses = icon(Does::Use, icons::CURSOR, to_say("Use the computer, and keep the marks"));
        all.extend([vec![Item { is_on: self.ink.fades(), ..fades }, uses], ends]);
        Bar(all)
    }

    /// The bar, or the button that is left of it. Says where it is.
    fn show_tools(&mut self, ui: &mut Ui, desktop: &Desktop, now: Instant) -> Rect {
        let (all, is_mirrored) = (ui.area(), desktop.words.is_from_right());
        let (place, response, mut does);
        if self.is_folded {
            place = lies(self.spot, Vec2::splat(HIGH), 0.5 * HIGH, is_mirrored, all);
            (does, response) = self.show_folded(ui, place, desktop);
        } else {
            let bar = self.bar(desktop, ui.ctx.theme.accent);
            let size = bar.size(ui, all.width() - 2.0 * LEAST);
            place = lies(self.spot, size, FOLDS, is_mirrored, all);
            (does, response) = bar.show_on(ui, place, desktop, Sense::Drag);
        }
        let end = if self.is_folded { 0.5 * HIGH } else { FOLDS };
        let x = if is_mirrored { place.min.x + end } else { place.max.x - end };
        self.seen = vec2(x, place.max.y - 0.5 * HIGH);
        if response.hovered && !self.is_folded {
            ui.ctx.set_cursor(Cursor::Grab);
        }
        if let (true, Some(pointer)) = (response.pressed, response.pointer) {
            self.pull = Some((pointer - self.seen, false));
        } else if let (true, Some(pointer), Some((held, has_moved))) = (response.held, response.pointer, &mut self.pull)
        {
            let to = pointer - *held;
            // A hand that clicks is never quite still.
            *has_moved |= to.distance(self.seen) > 4.0;
            if *has_moved {
                self.spot = Some(to);
                ui.ctx.request_repaint();
            }
        }
        if response.released {
            let has_moved = self.pull.take().is_some_and(|(_, has_moved)| has_moved);
            does = does.filter(|_| !has_moved);
        }
        if let Some(does) = does {
            self.act(does, now);
        }
        place
    }

    /// Small and round, so that it is out of the way in a video.
    fn show_folded(&self, ui: &mut Ui, place: Rect, desktop: &Desktop) -> (Option<Does>, alovira::Response) {
        panel(ui, place, 0.5 * HIGH);
        let id = ui.name("tools");
        let mut response = ui.interact(id, place, Sense::Drag);
        if response.focused {
            response.clicked |= ui.ctx.input.take_key(Key::Enter) || ui.ctx.input.take_key(Key::Space);
        }
        ui.focusable(&response);
        ui.focus_ring(id, place, 0.5 * HIGH);
        if response.hovered || response.held {
            ui.ctx.set_cursor(Cursor::Hand);
            let light = ui.surface.fill();
            ui.painter().fill(place.shrink(PAD), Corners::Capsule, light);
        }
        let middle = place.center();
        let text = ui.surface.text();
        let tool = ALL.iter().find(|(tool, ..)| *tool == self.stand.tool).map_or(icons::PEN, |(_, icon, _)| *icon);
        ui.painter().icon(middle, 20.0, if self.is_used { icons::CURSOR } else { tool }, text);
        if !self.is_used {
            let dot = Rect::from_center_size(middle + vec2(11.0, 11.0), Vec2::splat(10.0));
            let own = color(ink(self.stand.color, ui.ctx.theme.accent));
            ui.painter().fill(dot, Corners::Capsule, own);
            ui.painter().stroke(dot, Corners::Capsule, 1.0, text.fade(0.35));
        }
        let name = desktop.words.say("Show the tools");
        told(ui, &response, place, name);
        if (response.hovered || response.focused) && self.pull.is_none() {
            show_tip(ui, place, place, name);
        }
        (response.clicked.then_some(Does::Fold), response)
    }
}

/// Where the tools are on the screen. `end` is how far the spot lies from their end. It is on the last line.
fn lies(spot: Option<Vec2>, size: Vec2, end: f32, is_mirrored: bool, all: Rect) -> Rect {
    let (left, top) = match spot {
        None => (all.center().x - 0.5 * size.x, all.max.y - size.y - AWAY),
        Some(spot) => (if is_mirrored { spot.x - end } else { spot.x + end - size.x }, spot.y + 0.5 * HIGH - size.y),
    };
    let within = |at: f32, from: f32, to: f32| at.min(to - LEAST).max(from + LEAST).round();
    rect(within(left, all.min.x, all.max.x - size.x), within(top, all.min.y, all.max.y - size.y), size.x, size.y)
}

impl Program for Live {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let is_there = |id: ScreenId| desktop.screens.iter().any(|screen| screen.id == id);
        let screen = if is_there(self.screen) { Some(self.screen) } else { desktop.screens.first().map(|it| it.id) };
        let layer = |name, keys| {
            let edges = Edges { top: true, bottom: true, left: true, right: true };
            screen.map(|screen| Layer { name, screen, depth: Depth::Overlay, edges, size: (0, 0), keeps: -1, keys })
        };
        let keys = if self.is_used { Keys::Never } else { Keys::Always };
        // The tools come last, and lie above the marks.
        layer(MARKS, Keys::Never).into_iter().chain(layer(TOOLS, keys)).collect()
    }

    fn is_done(&self) -> bool {
        self.is_done
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        Some(self.bell.1.file())
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        !self.bell.1.take().is_empty()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let now = Instant::now();
        if layer.name == MARKS {
            self.draw_marks(ui, now);
            self.tell();
            // Without an input everything goes to what is below.
            return Look { input: self.is_used.then(Vec::new), ..Look::default() };
        }
        if layer.keys == Keys::Always {
            self.follow_keys(ui, desktop, now);
        }
        let look = rise(ui, |ui| {
            let place = self.show_tools(ui, desktop, now);
            let (from, size) = (place.min, place.size());
            let area = Area::new(from.x as i32, from.y as i32, size.x.ceil() as i32, size.y.ceil() as i32);
            let round = if self.is_folded { 0.5 * HIGH } else { bar::CORNERS };
            Look { input: Some(vec![area]), blurred: area.rounded(round as i32) }
        });
        self.tell();
        look
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
