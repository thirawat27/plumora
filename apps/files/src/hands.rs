//! Choosing, pulling and opening files with the pointer or a finger, and files that come from other programs.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use alovira::{Rect, Response, Ui, Vec2, rect, vec2};
use plumora_deeds::{Deed, Job, Kind};
use plumora_files::Trashed;
use plumora_look::surface::{Brought, CarryEvent};
use plumora_look::{Ask, Desktop, Icon, carried};

use crate::entry::Place;
use crate::pane::Pull;
use crate::state::{Carry, Files, Goal};
use crate::work::{Is, Task};

/// So far somebody pulls a file before it comes along.
pub const REACH: f32 = 6.0;
/// Of a file that follows the pointer.
const CARRIED: f32 = 48.0;

impl Files {
    /// Follows the button or the finger that is down. So far the list has gone up is `rolled`.
    pub fn point(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        (tab, side): (usize, usize),
        rolled: f32,
        desktop: &mut Desktop,
    ) {
        let (from, held) = (ui.ctx.input.press_origin, ui.ctx.input.modifiers);
        let down = vec2(0.0, rolled);
        // A finger that only scrolls chooses nothing. It does so when it goes up again.
        let is_finger = ui.ctx.input.touch;
        if response.pressed || response.secondary_clicked {
            self.tabs[tab].at = side;
            self.finish_naming((tab, side), false, desktop);
            ui.ctx.set_focus(None);
        }
        let pane = &mut self.tabs[tab].sides[side];
        let at = |point: Vec2, pane: &crate::pane::Pane| {
            let spot = pane.spots.iter().find(|(_, place)| place.shrink(1.0).contains(point));
            spot.and_then(|(number, _)| pane.list.get(*number)).map(|entry| entry.key.clone())
        };
        let mut opens = false;
        if response.pressed && !response.secondary_clicked {
            let key = at(from, pane);
            pane.pull = Pull::Nothing;
            match key {
                Some(_) if response.double_clicked && !held.shift && !held.ctrl => opens = true,
                Some(key) if held.shift => pane.chosen.until(&key, &pane.keys()),
                Some(key) if held.ctrl => pane.chosen.turn(&key),
                Some(key) if is_finger => pane.pull = Pull::Entry { key, was_chosen: true },
                Some(key) => {
                    let was_chosen = pane.chosen.has(&key);
                    if !was_chosen {
                        pane.chosen.only(&key);
                    }
                    pane.pull = Pull::Entry { key, was_chosen };
                }
                None => {
                    if !held.shift && !held.ctrl && !is_finger {
                        pane.chosen.clear();
                    }
                    pane.pull = Pull::Around(from + down, pane.chosen.clone());
                }
            }
        }
        // It lies over the files, so nobody else tells them that they were clicked twice.
        opens |= response.double_clicked && !response.pressed && at(from, pane).is_some();
        let now = ui.ctx.input.pointer.unwrap_or(from);
        if response.held && now.distance(from) > REACH && ui.ctx.may_lift() {
            match &pane.pull {
                Pull::Entry { key, .. } => {
                    let key = key.clone();
                    if !pane.chosen.has(&key) {
                        pane.chosen.only(&key);
                    }
                    pane.pull = Pull::Nothing;
                    self.take_along(ui, &key, from, (tab, side));
                }
                Pull::Around(begun, before) => {
                    let around = Rect::from_min_max(begun.min(now + down), begun.max(now + down));
                    let new = pane.reached(around.translate(down * -1.0), down, self.view.is_list);
                    let before = before.of(&pane.keys());
                    pane.chosen.set(new.into_iter().chain(before));
                }
                Pull::Nothing => {}
            }
        }
        let pane = &mut self.tabs[tab].sides[side];
        if if is_finger { response.clicked } else { response.released } {
            match std::mem::take(&mut pane.pull) {
                Pull::Entry { key, was_chosen: true } if !ui.ctx.input.canceled => pane.chosen.only(&key),
                _ => {}
            }
        }
        if !ui.ctx.input.down && !response.pressed {
            pane.pull = Pull::Nothing;
        }
        if opens {
            pane.pull = Pull::Nothing;
            let time = ui.ctx.time();
            return self.does(crate::does::Does::Open, time, desktop);
        }
        if response.secondary_clicked
            && let Some(point) = ui.ctx.input.pointer
        {
            match at(point, pane) {
                Some(key) if !pane.chosen.has(&key) => pane.chosen.only(&key),
                Some(_) => {}
                None => pane.chosen.clear(),
            }
            pane.pull = Pull::Nothing;
            let room = self.room;
            self.open_menu_at(ui, point, room, desktop);
        }
    }

    /// From now on what is chosen follows the pointer, also into other programs.
    fn take_along(&mut self, ui: &Ui, key: &OsStr, from: Vec2, (tab, side): (usize, usize)) {
        let pane = &self.tabs[tab].sides[side];
        let mut taken = pane.taken();
        // The one under the pointer lies on top of the others.
        taken.sort_by_key(|entry| entry.key != key);
        let Some(first) = taken.first() else { return };
        let Some(spot) = pane.at(&first.key).and_then(|at| pane.spots.iter().find(|(number, _)| *number == at)) else {
            return;
        };
        let drawing = |entry: &&crate::entry::Entry| {
            if entry.is_folder {
                Icon::Drawing(plumora_look::files::FOLDER)
            } else {
                Icon::Drawing(plumora_look::files::of_file(entry.name.as_ref()))
            }
        };
        let icons: Vec<Icon> = taken.iter().map(drawing).collect();
        let paths: Vec<PathBuf> = taken.iter().map(|entry| entry.path.clone()).collect();
        let held = (from - spot.1.min).min(vec2(CARRIED - 4.0, CARRIED - 4.0)).max(vec2(4.0, 4.0));
        self.ask = Some(Ask::Carry(carried(paths.clone(), &icons, held, ui.ctx.pixels_per_point())));
        self.carry = Some(Carry { paths, is_trash: pane.place == Place::Trash });
    }

    /// The best place for files under this point.
    fn goal_at(&self, (x, y): (f32, f32)) -> Option<Goal> {
        let inside = self.goals.iter().rev().filter(|(place, _)| place.contains(vec2(x, y)));
        inside.map(|(_, goal)| goal).find(|goal| self.may_go_to(goal)).cloned()
    }

    /// Nothing goes into itself, or where it is already.
    pub fn may_go_to(&self, goal: &Goal) -> bool {
        let Some(carry) = &self.carry else { return *goal != Goal::Trash };
        match goal {
            Goal::Trash => !carry.is_trash,
            Goal::Folder(folder) => !carry.paths.iter().any(|path| {
                folder.starts_with(path) || path.parent() == Some(folder) && !carry.is_trash && !self.holds_ctrl
            }),
        }
    }

    pub fn hear_carried(&mut self, event: CarryEvent, desktop: &mut Desktop) {
        match event {
            CarryEvent::Over(x, y) => self.over = Some((x, y)),
            CarryEvent::Dropped(x, y) => {
                let goal = self.goal_at((x, y));
                self.over = None;
                if let Some((carry, goal)) = self.carry.take().zip(goal) {
                    if carry.is_trash {
                        self.take_out(&carry.paths, &goal);
                    } else {
                        self.bring(carry.paths, &goal, None, desktop);
                    }
                }
            }
            CarryEvent::Left => self.over = None,
            // Somebody has let go here, and the place comes after it.
            CarryEvent::Ended if self.over.is_some() => {}
            CarryEvent::Ended => self.carry = None,
        }
    }

    /// What was in the trash goes to this folder.
    fn take_out(&mut self, paths: &[PathBuf], goal: &Goal) {
        let Goal::Folder(folder) = goal else { return };
        let entries = self.tabs.iter().flat_map(|tab| &tab.sides).flat_map(|pane| &pane.list);
        let taken = entries.filter(|entry| paths.contains(&entry.path)).filter_map(|entry| {
            let what = entry.trashed.clone()?;
            Some(what.going_to(folder.join(&entry.name)))
        });
        let mut all: Vec<Trashed> = taken.collect();
        all.sort_by(|one, other| one.from.cmp(&other.from));
        all.dedup();
        if !all.is_empty() {
            self.works.begin(Task::Deed(Deed::Restore(all)), Is::New);
        }
    }

    pub fn take_brought(&mut self, brought: Brought, desktop: &mut Desktop) {
        let goal = self.goal_at(brought.at);
        self.over = None;
        if let Some(goal) = goal {
            self.bring(brought.files, &goal, Some(brought.moves), desktop);
        }
    }

    /// On the same disk they move, and to another one they are copied, as everywhere. `moves` is what another program
    /// wants.
    fn bring(&mut self, paths: Vec<PathBuf>, goal: &Goal, moves: Option<bool>, desktop: &mut Desktop) {
        match goal {
            Goal::Trash => self.trash(paths),
            Goal::Folder(folder) => {
                let may_move = moves.unwrap_or(true) && !self.holds_ctrl;
                let moves = may_move && paths.iter().all(|path| are_on_one_disk(path, folder));
                let kind = if moves { Kind::Move } else { Kind::Copy };
                self.deed(Deed::Do(Job::into_folder(kind, &paths, folder)), desktop);
            }
        }
    }

    pub fn take_pasted(&mut self, files: Vec<PathBuf>, is_cut: bool, desktop: &mut Desktop) {
        let Some(folder) = self.seen().place.folder().map(Path::to_path_buf) else { return };
        if files.is_empty() {
            return;
        }
        let kind = if is_cut { Kind::Move } else { Kind::Copy };
        self.deed(Deed::Do(Job::into_folder(kind, &files, &folder)), desktop);
        if is_cut {
            self.cut = HashSet::new();
            self.ask = Some(Ask::EndCut);
        }
    }
}

impl crate::pane::Pane {
    /// Those that the frame touches, also above and below what is seen. `seen` is the frame on the screen.
    fn reached(&self, seen: Rect, down: Vec2, is_list: bool) -> Vec<OsString> {
        let Some((first, place)) = self.spots.first() else { return Vec::new() };
        let (row, size) = (first / self.columns, place.size());
        // All rows are equally high, so that the place of each one is known.
        let top = place.min.y + down.y - row as f32 * size.y;
        let in_row = |at: usize| {
            self.spots
                .iter()
                .find(|(number, _)| number % self.columns == at)
                .map(|(_, place)| (place.min.x, place.max.x))
        };
        let edge = if is_list { 2.0 } else { 12.0 };
        let sides: Vec<Option<(f32, f32)>> = (0..self.columns).map(in_row).collect();
        let (above, below) = (seen.min.y + down.y, seen.max.y + down.y);
        let touches = |number: usize| {
            let high = top + (number / self.columns) as f32 * size.y;
            let Some((left, right)) = sides[number % self.columns] else { return false };
            let place = rect(left, high, right - left, size.y).shrink(edge);
            place.min.x < seen.max.x && place.max.x > seen.min.x && place.min.y < below && place.max.y > above
        };
        self.list.iter().enumerate().filter(|(at, _)| touches(*at)).map(|(_, entry)| entry.key.clone()).collect()
    }
}

fn are_on_one_disk(path: &Path, folder: &Path) -> bool {
    let disk = |is: std::io::Result<std::fs::Metadata>| is.ok().map(|is| is.dev());
    let own = disk(std::fs::symlink_metadata(path));
    own.is_some() && own == disk(std::fs::metadata(folder))
}
