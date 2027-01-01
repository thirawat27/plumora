//! Choosing, pulling and opening icons, with the pointer, a finger or the keys.

use std::ffi::{OsStr, OsString};

use alovira::input::Key;
use alovira::{Rect, Response, Ui, Vec2, vec2};
use plumora_look::surface::CarryEvent;
use plumora_look::{Ask, Desktop};

use super::acts::Does;
use plumora_look::carried;

use super::bring::Goal;
use super::carry::Carry;
use super::deeds::Deed;
use super::grid::Cell;
use super::state::{Icons, Pull, Spot};
use super::tile::{self, icon_of, icon_place};
use plumora_deeds::Kind;

/// So far somebody pulls an icon before it comes along.
pub const REACH: f32 = 6.0;
/// What was typed so long ago, in seconds, does not belong to the same name.
const PAUSE: f64 = 1.0;

impl Icons {
    /// Follows the button or the finger that is down.
    pub(super) fn point(&mut self, ui: &mut Ui, response: &Response, desktop: &mut Desktop) {
        let (from, held) = (ui.ctx.input.press_origin, ui.ctx.input.modifiers);
        if response.pressed {
            self.finish_naming(false, desktop);
            let spot = self.at(from).cloned();
            let name = spot.as_ref().and_then(|spot| self.file(spot)).map(|file| file.name.clone());
            self.pull = Pull::Nothing;
            match name {
                _ if response.double_clicked && spot.is_some() && !held.shift && !held.ctrl => self.open(desktop),
                Some(name) if held.shift => self.chosen.until(&name, &self.shown()),
                Some(name) if held.ctrl => self.chosen.turn(&name),
                Some(name) => {
                    let was_chosen = self.chosen.has(&name);
                    if !was_chosen {
                        self.chosen.only(&name);
                    }
                    self.pull = Pull::Icon { name, was_chosen };
                }
                None => {
                    if !held.shift && !held.ctrl {
                        self.chosen.clear();
                    }
                    self.pull = Pull::Around(self.chosen.clone());
                }
            }
        }
        let now = ui.ctx.input.pointer.unwrap_or(from);
        if response.held && now.distance(from) > REACH && ui.ctx.may_lift() {
            match &self.pull {
                Pull::Icon { name, .. } => {
                    let name = name.clone();
                    self.pull = Pull::Nothing;
                    self.take(ui, &name, from, desktop);
                }
                Pull::Around(before) => {
                    let around = Rect::from_min_max(from.min(now), from.max(now));
                    let mut chosen = before.clone();
                    let inside = |spot: &&Spot| {
                        let place = spot.place.shrink(10.0);
                        place.min.x < around.max.x
                            && place.max.x > around.min.x
                            && place.min.y < around.max.y
                            && place.max.y > around.min.y
                    };
                    let new = self.spots.iter().filter(inside).filter_map(|spot| self.file(spot));
                    let before = before.of(&self.names());
                    chosen.set(new.map(|file| file.name.clone()).chain(before));
                    self.chosen = chosen;
                }
                Pull::Nothing => {}
            }
        }
        if response.released
            && let Pull::Icon { name, was_chosen: true } = std::mem::take(&mut self.pull)
            && !ui.ctx.input.canceled
        {
            self.chosen.only(&name);
        }
        if !ui.ctx.input.down {
            self.pull = Pull::Nothing;
        }
    }

    /// From now on what is chosen follows the pointer, also into other programs.
    pub(super) fn take(&mut self, ui: &Ui, name: &OsStr, from: Vec2, desktop: &Desktop) {
        let mut names = self.chosen.of(&self.shown());
        names.retain(|one| one != name);
        names.insert(0, name.to_os_string());
        let scale = ui.ctx.pixels_per_point();
        let pixels = (tile::ICON * scale).round() as u32;
        let file = |name: &OsString| self.seen.files.iter().find(|file| file.name == *name);
        let icons: Vec<_> = names.iter().filter_map(file).map(|file| icon_of(file, desktop, pixels)).collect();
        let Some(spot) = self.at(from) else { return };
        let held = from - icon_place(spot.place).min;
        let paths = names.iter().filter_map(|name| self.path(name)).collect();
        self.ask = Some(Ask::Carry(carried(paths, &icons, held, scale)));
        self.carry = Some(Carry { names, from, over: Some(from), has_ended: false });
    }

    /// Where the icons would go that are carried.
    pub(super) fn goal(&self, at: Vec2) -> Option<Vec<(OsString, Cell)>> {
        let (grid, carry) = (self.grid.as_ref()?, self.carry.as_ref()?);
        let (from, to) = (grid.at(carry.from), grid.at(at));
        let away = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
        let (mut own, mut others) = (Vec::new(), Vec::new());
        for spot in &self.spots {
            match self.file(spot).filter(|file| carry.names.contains(&file.name)) {
                Some(file) => own.push((file.name.clone(), spot.cell)),
                None => others.push(spot.cell),
            }
        }
        let cells: Vec<Cell> = own.iter().map(|(_, cell)| *cell).collect();
        let new = grid.shifted(&cells, &others, away);
        (away != (0, 0)).then(|| own.into_iter().map(|(name, _)| name).zip(new).collect())
    }

    pub fn carried(&mut self, event: CarryEvent, desktop: &mut Desktop) {
        match (event, &mut self.carry) {
            (CarryEvent::Over(x, y), Some(carry)) => carry.over = Some(vec2(x, y)),
            (CarryEvent::Over(x, y), None) => self.above = Some(vec2(x, y)),
            (CarryEvent::Left, None) => self.above = None,
            (CarryEvent::Dropped(x, y), Some(carry)) => {
                let (at, names) = (vec2(x, y), std::mem::take(&mut carry.names));
                if let Some(folder) = self.folder_at(at, &names) {
                    self.carry = None;
                    let files = names.iter().filter_map(|name| self.path(name)).collect();
                    return self
                        .bring(files, Goal { kind: Kind::Move, folder: Some(folder), at: Some(at), is_pasted: false });
                }
                if let Some(carry) = &mut self.carry {
                    carry.names = names;
                }
                let goal = self.goal(at);
                self.carry = None;
                if let Some(goal) = goal {
                    let goal = goal.into_iter().map(|(name, cell)| (name, Some(cell))).collect();
                    self.act(Deed::Place(goal), desktop);
                }
            }
            (CarryEvent::Left, Some(carry)) if !carry.has_ended => carry.over = None,
            // Somebody has let go here, and the place comes after it.
            (CarryEvent::Ended, Some(carry)) if carry.over.is_some() && !carry.has_ended => carry.has_ended = true,
            _ => self.carry = None,
        }
    }

    pub(super) fn press(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        let time = ui.ctx.time();
        let input = &mut ui.ctx.input;
        let shift = input.modifiers.shift;
        if input.take_shortcut('a') {
            self.chosen.set(self.shown());
        }
        let (copies, undoes, redoes) = (input.take_shortcut('c'), input.take_shortcut('z'), input.take_shortcut('y'));
        let (cuts, pastes) = (input.take_shortcut('x'), input.take_shortcut('v'));
        let makes = shift && input.take_shortcut('n');
        let (opens, trashes, leaves) =
            (input.take_key(Key::Enter), input.take_key(Key::Delete), input.take_key(Key::Escape));
        let (home, end) = (input.take_key(Key::Home), input.take_key(Key::End));
        let ways = [(Key::Left, (-1, 0)), (Key::Right, (1, 0)), (Key::Up, (0, -1)), (Key::Down, (0, 1))];
        // A slow picture can hold several of them.
        let mut gone = Vec::new();
        for (key, way) in ways {
            while input.take_key(key) {
                gone.push(way);
            }
        }
        let text = std::mem::take(&mut input.text);
        if home || end {
            self.go(None, end, shift);
        } else {
            for way in gone {
                self.go(Some(way), false, shift);
            }
        }
        if !text.trim().is_empty() {
            let before = if time - self.typed.1 < PAUSE { std::mem::take(&mut self.typed.0) } else { String::new() };
            self.typed = (before + &text.to_lowercase(), time);
            let all = self.spots.iter().filter_map(|spot| self.file(spot));
            let found = all.into_iter().find(|file| file.title.to_lowercase().starts_with(&self.typed.0));
            if let Some(name) = found.map(|file| file.name.clone()) {
                self.chosen.only(&name);
            }
        }
        for (is, does) in [
            (leaves, None),
            (copies, Some(Does::Copy)),
            (cuts, Some(Does::Cut)),
            (pastes, Some(Does::Paste)),
            (undoes && !shift, Some(Does::Undo)),
            (redoes || undoes && shift, Some(Does::Redo)),
            (trashes, Some(Does::Trash)),
            (opens, Some(Does::Open)),
            (makes, Some(Does::NewFolder)),
        ] {
            match does.filter(|_| is) {
                Some(Does::Paste) => (self.ask, self.pastes) = (Some(Ask::Paste), Some(None)),
                Some(Does::NewFolder) => {
                    self.clicked = self.grid.as_ref().map_or(Vec2::ZERO, |grid| grid.place((0, 0)).center());
                    self.does(ui, Does::NewFolder, desktop);
                }
                Some(does) => self.does(ui, does, desktop),
                None if is => self.chosen.clear(),
                None => {}
            }
        }
    }

    /// To the next icon, or to the first or last one.
    pub(super) fn go(&mut self, way: Option<(i32, i32)>, to_end: bool, with_shift: bool) {
        let files: Vec<&Spot> = self.spots.iter().filter(|spot| spot.file.is_some()).collect();
        let own = |spot: &&&Spot| self.file(spot).is_some_and(|file| Some(file.name.as_os_str()) == self.chosen.last());
        let from = files.iter().find(own).map(|spot| spot.cell);
        let next = match (way, from) {
            (Some(way), Some(from)) => {
                let cells: Vec<Cell> = files.iter().map(|spot| spot.cell).collect();
                self.grid.as_ref().and_then(|grid| grid.beside(from, &cells, way)).or(Some(from))
            }
            _ if to_end => files.last().map(|spot| spot.cell),
            _ => files.first().map(|spot| spot.cell),
        };
        let next = files.iter().find(|spot| Some(spot.cell) == next).and_then(|spot| self.file(spot));
        if let Some(name) = next.map(|file| file.name.clone()) {
            if with_shift {
                self.chosen.until(&name, &self.shown());
            } else {
                self.chosen.only(&name);
            }
        }
    }
}
