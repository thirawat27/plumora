//! What the hand and the keys do with the icons: choose some, move them, and drop them somewhere.

use super::*;
use crate::files::{self, Way};
use alovira::input::Key;

/// How far the pointer goes with a pressed button before that moves an icon.
const REACH: f32 = 8.0;

/// The Enter key opens no more than so many at once.
const MOST_TO_OPEN: usize = 12;

/// An icon below a pressed button.
pub(super) struct Held {
    pub key: String,
    from: Vec2,
    pub at: Vec2,
    pub moves: bool,
}

/// The frame that is drawn around icons to choose them.
pub(super) struct Band {
    from: Vec2,
    to: Vec2,
    pub moves: bool,
    /// What was chosen before.
    base: HashSet<String>,
    /// Whether it turns the choice of each around.
    turns: bool,
}

impl Band {
    pub fn place(&self) -> Rect {
        // Also a straight line goes through icons.
        Rect { min: self.from.min(self.to), max: self.from.max(self.to) + Vec2::splat(1.0) }
    }
}

/// Files that the compositor carries over the icons.
pub struct Over {
    pub at: Vec2,
    /// Those of which it is known where they are.
    pub files: Vec<PathBuf>,
    /// The icons, if they come from here.
    pub keys: Vec<String>,
}

/// Whether a file is on the disk of a folder, as far as that is known.
pub(super) struct Near {
    file: PathBuf,
    folder: PathBuf,
    is_near: bool,
}

impl Shell {
    fn item_in(&self, cell: Cell) -> Option<&Item> {
        let index = self.desk.places.iter().position(|place| *place == Some(cell))?;
        self.desk.items.get(index)
    }

    /// The icon below a point, and not the room beside it.
    fn item_at(&self, at: Vec2) -> Option<&Item> {
        let cell = self.cell_at(at);
        self.item_in(cell).filter(|_| self.cell_place(cell).shrink(2.0).contains(at))
    }

    /// The beginning of a frame, or what the free desktop offers. The pointer is where it is in the room.
    pub(super) fn follow_ground(&mut self, ui: &mut Ui, at: Option<Vec2>, has_rested: bool) {
        let input = &ui.ctx.input;
        let (pressed, second, held) = (input.pressed, input.secondary_clicked || has_rested, input.down);
        let (is_finger, modifiers) = (input.touch, input.modifiers);
        let Some(at) = at else { return };
        if (pressed || second) && self.item_at(at).is_none() {
            let keeps = pressed && (modifiers.ctrl || modifiers.shift);
            if !keeps {
                self.leave_icon();
            }
            // Those that were drawn before have changed too.
            ui.ctx.request_repaint();
            if second {
                return self.offer_desk(at);
            }
            let base = if keeps { self.chosen_keys() } else { HashSet::new() };
            let band = Band { from: at, to: at, moves: false, base, turns: modifiers.ctrl };
            self.desk.band = (!is_finger).then_some(band);
        }
        let Some(mut band) = self.desk.band.take() else { return };
        band.to = at;
        band.moves |= at.distance(band.from) > REACH;
        if band.moves {
            let place = band.place();
            let own = &self.desk;
            let shown = own.items.iter().zip(&own.places).filter_map(|(item, cell)| Some((item, (*cell)?)));
            let inside = shown.filter(|(item, cell)| {
                item.key != MORE && self.cell_place(*cell).shrink(6.0).intersects(place)
            });
            let inside: HashSet<String> = inside.map(|(item, _)| item.key.clone()).collect();
            let chosen: HashSet<String> = if band.turns {
                band.base.symmetric_difference(&inside).cloned().collect()
            } else {
                band.base.union(&inside).cloned().collect()
            };
            if self.desk.chosen != chosen {
                self.desk.selected =
                    self.desk.items.iter().map(|item| &item.key).find(|key| chosen.contains(*key)).cloned();
                self.desk.anchor = self.desk.selected.clone();
                self.desk.chosen = chosen;
                ui.ctx.request_repaint();
            }
        }
        if held {
            self.desk.band = Some(band);
        } else {
            ui.ctx.request_repaint();
        }
    }

    fn chosen_keys(&self) -> HashSet<String> {
        self.chosen().into_iter().map(|item| item.key).collect()
    }

    /// Chooses or leaves one, and leaves the others as they are.
    fn turn_choice(&mut self, key: &str) {
        self.desk.chosen = self.chosen_keys();
        let own = &mut self.desk;
        if !own.chosen.remove(key) {
            own.chosen.insert(key.to_string());
        }
        (own.selected, own.anchor) = (Some(key.to_string()), Some(key.to_string()));
        if own.chosen.is_empty() {
            own.selected = None;
        }
        own.turn += 1;
    }

    /// Chooses everything between the one where a choice began and this one, as they stand there.
    fn choose_up_to(&mut self, key: &str, keeps: bool) {
        let own = &self.desk;
        let mut all: Vec<(Cell, &String)> = own
            .items
            .iter()
            .zip(&own.places)
            .filter(|(item, _)| item.key != MORE)
            .filter_map(|(item, cell)| Some(((*cell)?, &item.key)))
            .collect();
        all.sort();
        let index = |key: &str| all.iter().position(|(_, known)| *known == key);
        let Some(to) = index(key) else { return };
        let anchor = own.anchor.clone().or(own.selected.clone()).unwrap_or(key.to_string());
        let from = index(&anchor).unwrap_or(to);
        let mut chosen: HashSet<String> =
            all[from.min(to)..=from.max(to)].iter().map(|(_, key)| key.to_string()).collect();
        if keeps {
            chosen.extend(self.chosen_keys());
        }
        let own = &mut self.desk;
        (own.chosen, own.selected, own.anchor) = (chosen, Some(key.to_string()), Some(anchor));
        own.turn += 1;
    }

    /// What the pointer does with an icon. Whether it moves it.
    pub(super) fn follow_hand(&mut self, ui: &mut Ui, item: &Item, r: &Response, at: Vec2) -> bool {
        let modifiers = ui.ctx.input.modifiers;
        if r.pressed || r.secondary_clicked {
            if r.pressed && modifiers.shift {
                self.choose_up_to(&item.key, modifiers.ctrl);
            } else if r.pressed && modifiers.ctrl {
                self.turn_choice(&item.key);
            } else if self.desk.chosen.contains(&item.key) {
                self.desk.selected = Some(item.key.clone());
            } else {
                self.choose_only(&item.key);
            }
            // Those that were drawn before this one have changed too.
            ui.ctx.request_repaint();
        }
        if r.secondary_clicked {
            self.desk.held = None;
            self.offer_chosen(item, at);
        } else if r.double_clicked {
            self.desk.held = None;
            self.open_item(item, at);
        } else if r.pressed {
            self.desk.held = Some(Held { key: item.key.clone(), from: at, at, moves: false });
        }
        let is_canceled = ui.ctx.input.canceled;
        let Some(held) = self.desk.held.as_mut().filter(|held| held.key == item.key) else { return false };
        if r.held {
            held.at = at;
            held.moves |= at.distance(held.from) > REACH;
            let moves = held.moves;
            // From here on the compositor carries it, also to other programs. It does so only for a mouse.
            if moves && self.desk.can_drag && item.is_file() && !ui.ctx.input.touch {
                self.desk.held = None;
                if !self.is_chosen(&item.key) {
                    self.turn_choice(&item.key);
                }
                self.desk.errands.push(Errand::Drag);
                return false;
            }
            return moves;
        }
        let was_moved = held.moves;
        self.desk.held = None;
        if r.released && !is_canceled {
            if was_moved {
                let keys = self.keys_with(&item.key);
                self.drop_icons(&keys, &item.key, at, None);
            } else if !modifiers.ctrl && !modifiers.shift {
                self.choose_only(&item.key);
            }
        }
        ui.ctx.request_repaint();
        false
    }

    /// Everything that is chosen, if this one is among it.
    fn keys_with(&self, key: &str) -> Vec<String> {
        if self.is_chosen(key) {
            self.chosen().into_iter().map(|item| item.key).collect()
        } else {
            vec![key.to_string()]
        }
    }

    // ---- Where they are dropped

    /// Whether the compositor carries this one now.
    pub(super) fn is_carried(&self, key: &str) -> bool {
        self.desk.over.as_ref().is_some_and(|over| over.keys.iter().any(|known| known == key))
    }

    /// Whether what is moved would go into this one.
    pub(super) fn is_target(&self, item: &Item, cell: Cell) -> bool {
        let own = &self.desk;
        let held = own.held.as_ref().filter(|held| held.moves);
        let (at, keys) = match (&own.over, held) {
            (Some(over), _) => (over.at, over.keys.clone()),
            (None, Some(held)) => (held.at, self.keys_with(&held.key)),
            (None, None) => return false,
        };
        let has_files = keys.is_empty() || keys.iter().any(|key| !key.contains('/'));
        has_files && self.cell_at(at) == cell && takes(item) && !keys.contains(&item.key)
    }

    #[cfg(test)]
    pub(super) fn drop_icon(&mut self, key: &str, at: Vec2) {
        self.drop_icons(&[key.to_string()], key, at, None);
    }

    /// Icons were let go: in the trash, in a folder, or in other cells. An icon that was there takes the old
    /// cell of the one that comes.
    pub(super) fn drop_icons(&mut self, keys: &[String], grabbed: &str, at: Vec2, way: Option<Way>) {
        let target = self.cell_at(at);
        let own = &self.desk;
        let moved: Vec<&Item> = own.items.iter().filter(|item| keys.contains(&item.key)).collect();
        if let Some(other) = self.item_in(target).filter(|item| !keys.contains(&item.key)).cloned() {
            let files: Vec<PathBuf> =
                moved.iter().filter(|item| item.is_file()).map(|item| item.path.clone()).collect();
            if takes(&other) && !files.is_empty() {
                return self.give_to(&other, files, way);
            }
        }
        if way == Some(Way::Copy) {
            let files = moved.iter().filter(|item| item.is_file()).map(|item| item.path.clone()).collect();
            return self.take_files(files, at, way);
        }
        // Below something on the desktop nobody would find it.
        let [covered, _] = self.covered_cells(own.screen, self.grid(), |cell| self.cell_place(cell));
        if self.style.icons_sorted || covered.contains(&target) {
            return;
        }
        let cell_of = |key: &str| {
            let index = own.items.iter().position(|item| item.key == key)?;
            own.places.get(index).copied().flatten()
        };
        let Some(from) = cell_of(grabbed) else { return };
        let (columns, rows) = self.grid();
        let by = |now: u32, from: u32, to: u32, count: u32| {
            (i64::from(now) + i64::from(to) - i64::from(from)).clamp(0, i64::from(count) - 1) as u32
        };
        let mut new: Vec<(String, Cell)> = Vec::new();
        let mut free: Vec<Cell> = Vec::new();
        for key in moved.iter().map(|item| &item.key).filter(|key| *key != MORE) {
            // Those without a place find one later.
            let Some(old) = cell_of(key) else { continue };
            let cell = (by(old.0, from.0, target.0, columns), by(old.1, from.1, target.1, rows));
            free.push(old);
            new.push((key.clone(), cell));
        }
        // At the edge of the screen two can want the same cell. One of them finds another one, and so does
        // what would stand below something.
        let mut taken = HashSet::new();
        new.retain(|(_, cell)| !covered.contains(cell) && taken.insert(*cell));
        free.retain(|cell| !taken.contains(cell));
        let there: Vec<String> = taken
            .iter()
            .filter_map(|cell| self.item_in(*cell))
            .filter(|item| !keys.contains(&item.key) && item.key != MORE)
            .map(|item| item.key.clone())
            .collect();
        let own = &mut self.desk;
        keys.iter().for_each(|key| _ = own.cells.remove(key));
        own.cells.extend(new);
        for key in there {
            match free.pop() {
                Some(cell) => _ = own.cells.insert(key, cell),
                None => _ = own.cells.remove(&key),
            }
        }
        self.place_icons();
    }

    /// Something in a folder, the trash or a program.
    fn give_to(&mut self, item: &Item, files: Vec<PathBuf>, way: Option<Way>) {
        match &item.kind {
            Kind::Trash => self.throw_away(files),
            Kind::Program(_) => self.open_with(item, files),
            _ => self.put_into(files, item.path.clone(), way),
        }
    }

    /// Files are carried over the icons, or away from them again.
    pub fn carry(&mut self, over: Option<Over>) {
        let cell = |over: &Option<Over>| over.as_ref().map(|over| self.cell_at(over.at));
        if cell(&over) != cell(&self.desk.over) {
            self.desk.turn += 1;
        }
        self.desk.over = over;
        self.desk.near = None;
    }

    /// They are somewhere else over the icons, or no longer there. Whether that changes something.
    pub fn carry_to(&mut self, at: Option<Vec2>) -> bool {
        let Some(at) = at else {
            self.carry(None);
            return true;
        };
        let cell = self.cell_at(at);
        let Some(over) = &mut self.desk.over else { return false };
        let before = std::mem::replace(&mut over.at, at);
        self.cell_at(before) != cell
    }

    /// Where a point of the view with the icons is in the room that they have, if the view is so wide.
    pub fn in_room(&self, at: Vec2, width: u32) -> Vec2 {
        let shift = if self.language.starts_right() { width as f32 - self.icons_room().x } else { 0.0 };
        vec2(at.x - shift, at.y)
    }

    /// Where a point of the wallpaper is in that view.
    pub fn of_paper(&self, at: Vec2, width: u32) -> Vec2 {
        let shift = if self.language.starts_right() { width as f32 - self.icons_room().x } else { 0.0 };
        let screen = self.main_screen().unwrap_or(0);
        let (taken, away) = (self.taken(screen), self.away_on_desk(screen));
        vec2(at.x - taken.left - away.left + shift, at.y - taken.top - away.top)
    }

    /// What would happen to the files that are carried here, if they were let go now. A copy, until it is known
    /// whether they are on the same disk.
    pub fn way_of_drop(&mut self) -> Way {
        let Some(over) = &self.desk.over else { return Way::Copy };
        let folder = match self.item_at(over.at).filter(|item| takes(item) && !over.keys.contains(&item.key))
        {
            Some(item) if item.kind == Kind::Trash => return Way::Move,
            Some(Item { kind: Kind::Program(_), .. }) => return Way::Copy,
            Some(item) => Some(item.path.clone()),
            None if !over.keys.is_empty() => return Way::Move,
            None => desk::folder(),
        };
        let Some((file, folder)) = over.files.first().cloned().zip(folder) else { return Way::Copy };
        if self.is_near(file, folder) { Way::Move } else { Way::Copy }
    }

    /// Asks in a thread. A disk in the network can take for ever to answer.
    fn is_near(&mut self, file: PathBuf, folder: PathBuf) -> bool {
        if let Some(near) = self.desk.near.as_ref().filter(|near| near.file == file && near.folder == folder)
        {
            return near.is_near;
        }
        self.desk.near = Some(Near { file: file.clone(), folder: folder.clone(), is_near: false });
        // One that never answers holds up only the questions about the same places.
        let lane = format!("disk of {} and {}", file.parent().unwrap_or(&file).display(), folder.display());
        let (own_file, own_folder) = (file.clone(), folder.clone());
        self.worker.ask(
            &lane,
            move || files::is_same_disk(&file, &folder),
            move |shell, is_near| {
                let near = shell.desk.near.as_mut();
                if let Some(near) = near.filter(|near| near.file == own_file && near.folder == own_folder) {
                    near.is_near = is_near;
                    shell.desk.has_new_way = true;
                }
            },
        );
        false
    }

    /// The files that were carried here are let go.
    pub fn drop_carried(&mut self, way: Option<Way>) {
        let Some(over) = self.desk.over.take() else { return };
        self.desk.turn += 1;
        if let Some(grabbed) = over.keys.first().cloned() {
            return self.drop_icons(&over.keys, &grabbed, over.at, way);
        }
        if over.files.is_empty() {
            return;
        }
        match self.item_in(self.cell_at(over.at)).filter(|item| takes(item)).cloned() {
            Some(item) => self.give_to(&item, over.files, way),
            None => self.take_files(over.files, over.at, way),
        }
    }

    /// The keys of the icons that are carried now, the one below the pointer first.
    pub fn keys_to_carry(&self) -> (Vec<String>, Vec<PathBuf>) {
        let first = self.desk.selected.clone();
        let mut chosen = self.chosen();
        chosen.sort_by_key(|item| Some(&item.key) != first.as_ref());
        let files = chosen.iter().filter(|item| item.is_file()).map(|item| item.path.clone()).collect();
        (chosen.into_iter().map(|item| item.key).collect(), files)
    }

    // ---- The keys

    /// The arrows go from one to the next, and a letter to the next one that begins with it.
    pub(super) fn use_icon_keys(&mut self, ui: &mut Ui) {
        let modifiers = ui.ctx.input.modifiers;
        for key in ui.ctx.input.take_keys() {
            let way = match key {
                // What is right on the screen is right, also where the language starts there.
                Key::Left | Key::Right => {
                    let on = (key == Key::Right) != self.language.starts_right();
                    vec2(if on { 1.0 } else { -1.0 }, 0.0)
                }
                Key::Up => vec2(0.0, -1.0),
                Key::Down => vec2(0.0, 1.0),
                Key::Home | Key::End => {
                    self.go_to_end(key == Key::End, modifiers.shift);
                    continue;
                }
                Key::Enter => {
                    self.open_chosen();
                    continue;
                }
                Key::Delete if modifiers.shift => {
                    self.ask_to_delete(self.chosen_files());
                    continue;
                }
                Key::Delete => {
                    let files = self.chosen_files();
                    if !files.is_empty() {
                        self.leave_icon();
                        self.throw_away(files);
                    }
                    continue;
                }
                Key::Space => {
                    if let Some(key) = self.desk.selected.clone() {
                        if modifiers.ctrl { self.turn_choice(&key) } else { self.choose_only(&key) }
                    }
                    continue;
                }
                Key::Char(letter) if modifiers.command => {
                    self.use_shortcut(letter, modifiers.shift);
                    continue;
                }
                _ => continue,
            };
            let now = self.desk.items.iter().position(|item| Some(&item.key) == self.desk.selected.as_ref());
            if let Some(next) = next_to(&self.desk.places, now, way) {
                self.go_to(next, modifiers.shift, modifiers.ctrl);
            }
        }
        let typed = ui.ctx.input.text.trim().to_lowercase();
        if let Some(letter) = typed.chars().next() {
            let names: Vec<String> = self.desk.items.iter().map(|item| self.name_of_item(item)).collect();
            let now = self.desk.items.iter().position(|item| Some(&item.key) == self.desk.selected.as_ref());
            let first = now.map_or(0, |now| now + 1);
            let count = names.len();
            let begins = |index: &usize| {
                self.desk.places.get(*index).is_some_and(Option::is_some)
                    && names[*index].to_lowercase().starts_with(letter)
            };
            if let Some(next) = (first..first + count).map(|index| index % count).find(begins) {
                self.go_to(next, false, false);
            }
        }
    }

    /// The keys are for this one now. With Shift everything up to it is chosen, and with Ctrl nothing changes.
    fn go_to(&mut self, index: usize, up_to: bool, only_go: bool) {
        let Some(key) = self.desk.items.get(index).map(|item| item.key.clone()) else { return };
        if up_to {
            self.choose_up_to(&key, false);
        } else if only_go {
            self.desk.chosen = self.chosen_keys();
            self.desk.selected = Some(key);
        } else {
            self.choose_only(&key);
        }
    }

    fn go_to_end(&mut self, is_last: bool, up_to: bool) {
        let places = self.desk.places.iter().enumerate();
        let places = places.filter_map(|(index, place)| Some(((*place)?, index)));
        if let Some((_, index)) = if is_last { places.max() } else { places.min() } {
            self.go_to(index, up_to, false);
        }
    }

    fn use_shortcut(&mut self, letter: char, shift: bool) {
        match letter {
            'a' => self.choose_all(),
            'c' => self.copy_files(false),
            'x' => self.copy_files(true),
            'v' => self.paste_files(None),
            'z' if !shift => self.undo_last(),
            'n' if shift => self.make_folder(),
            _ => {}
        }
    }

    fn open_chosen(&mut self) {
        let chosen = self.chosen();
        let Some(selected) = self.selected().cloned() else { return };
        let at = self.middle_of_item(&selected.key);
        if chosen.len() > MOST_TO_OPEN {
            return self.offer_chosen(&selected, at);
        }
        chosen.iter().for_each(|item| self.open_item(item, at));
    }
}

/// Whether something can be done with files that are dropped on it.
fn takes(item: &Item) -> bool {
    item.takes_files() || matches!(item.kind, Kind::Program(_))
}

/// The one that is nearest in the direction of an arrow. The first arrow finds the first one.
fn next_to(places: &[Option<Cell>], now: Option<usize>, way: Vec2) -> Option<usize> {
    let point = |(column, row): Cell| vec2(column as f32, row as f32);
    let all = places.iter().enumerate().filter_map(|(index, place)| Some((index, (*place)?)));
    let Some(from) = now.and_then(|now| *places.get(now)?).map(point) else {
        return all.min_by_key(|(_, cell)| *cell).map(|(index, _)| index);
    };
    let far = |cell: Cell| {
        let by = point(cell) - from;
        let (along, beside) = (by.x * way.x + by.y * way.y, (by.x * way.y - by.y * way.x).abs());
        (along > 0.0).then_some(along + beside * 4.0)
    };
    let near = all.filter_map(|(index, cell)| Some((index, far(cell)?)));
    near.min_by(|one, other| one.1.total_cmp(&other.1)).map(|(index, _)| index)
}
