//! What the keys do in the window. Nothing needs a pointer.

use alovira::Ui;
use alovira::input::Key as Press;
use plumora_look::{Desktop, Program};

use crate::rows::Key;
use crate::state::{PROCESSES, Tasks};
use crate::tree::{Way, back, on};

/// What is above the list and below it.
const AROUND: f32 = 280.0;

impl Tasks {
    /// Before everything else, so that nothing else hears these. Says how far somebody wants to move what is no list.
    pub fn press(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> f32 {
        let function = desktop.function.take();
        if self.about.is_some() || self.popup().is_some() {
            return 0.0;
        }
        match function {
            Some(3 | 4) => self.seeks = true,
            Some(5) => {
                if self.tab == PROCESSES {
                    self.turn_tree();
                } else {
                    self.go_to_tab(PROCESSES);
                    self.keep(|kept| kept.is_tree = true);
                }
            }
            Some(number @ (9 | 10)) => {
                if let Some(key) = self.chosen.clone() {
                    let spot = self.spot(ui.area());
                    self.open_row_menu(ui, spot, &key, number == 9, desktop);
                }
            }
            _ => {}
        }
        self.seeks |= ui.ctx.input.take_shortcut('f');
        let is_writing = self.field.is_some() && ui.ctx.focus() == self.field;
        if is_writing {
            self.write(ui);
        } else {
            self.sign(ui, desktop);
        }
        if self.has_list() {
            self.walk(ui, is_writing, desktop);
        } else if self.tab > crate::state::SUMS {
            return crate::sensors::moved(ui);
        }
        0.0
    }

    /// In the field these two lead out of it, and everything else is written.
    fn write(&mut self, ui: &mut Ui) {
        if ui.ctx.input.take_key(Press::Escape) {
            self.wanted.clear();
            ui.ctx.set_focus(None);
        }
    }

    fn sign(&mut self, ui: &mut Ui, desktop: &Desktop) {
        if ui.ctx.input.take_shortcut('c')
            && let Some(key) = self.chosen.clone().filter(|_| self.has_list())
        {
            self.copy_line(&key);
        }
        if ui.ctx.input.modifiers.ctrl || ui.ctx.input.modifiers.alt {
            return;
        }
        let typed = std::mem::take(&mut ui.ctx.input.text);
        for sign in typed.chars() {
            match sign {
                '/' => self.seeks = true,
                '+' | '=' if self.is_tree() => self.fold(false),
                '-' if self.is_tree() => self.fold(true),
                _ => {}
            }
        }
        // A button that has the keyboard needs it for itself, but the chosen row does nothing with it.
        let is_free = ui.ctx.focus().is_none() || self.is_on_chosen();
        if is_free && ui.ctx.input.take_key(Press::Space) {
            self.rests = !self.rests;
        }
        if is_free && ui.ctx.input.take_key(Press::Enter) {
            self.open_about_chosen(desktop);
        }
    }

    fn is_on_chosen(&self) -> bool {
        self.focused.is_some() && self.focused == self.chosen
    }

    /// Folds what is open, and opens what is folded.
    pub fn turn(&mut self, key: Key) {
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
    }

    fn fold(&mut self, is_closed: bool) {
        if let Some(key) = self.chosen.clone() {
            if is_closed {
                self.folded.insert(key);
            } else {
                self.folded.remove(&key);
            }
        }
    }

    /// The arrows go from one row to the next, and in a tree to the sides as well.
    fn walk(&mut self, ui: &mut Ui, is_writing: bool, desktop: &Desktop) {
        let page = ((ui.area().height() - AROUND) / crate::list::HIGH).max(1.0) as isize;
        let ways = [
            (Press::Up, -1),
            (Press::Down, 1),
            (Press::PageUp, -page),
            (Press::PageDown, page),
            (Press::Home, isize::MIN / 2),
            (Press::End, isize::MAX / 2),
        ];
        let sides = [Press::Left, Press::Right];
        let is_free = ui.ctx.focus().is_none() || self.focused.is_some();
        // From the field the way down leads into the list.
        let is_mine = |key: &Press| if is_writing { *key == Press::Down } else { is_free };
        let input = &ui.ctx.input;
        let is_any = ways.iter().map(|(key, _)| key).chain(&sides).any(|key| is_mine(key) && input.key(*key));
        if !is_any {
            return;
        }
        let rows = self.rows(desktop);
        let place = |key: &Option<Key>| key.as_ref().and_then(|key| rows.iter().position(|row| row.key == *key));
        let mut at = place(&self.focused.clone().or_else(|| self.chosen.clone())).filter(|_| !is_writing);
        let before = at;
        for (key, step) in ways {
            while is_mine(&key) && input_has(ui, key, at, rows.len()) {
                let last = rows.len() as isize - 1;
                let to = at.map_or(if key == Press::End { last } else { 0 }, |at| at as isize + step);
                at = (last >= 0).then(|| to.clamp(0, last) as usize);
            }
        }
        if let Some(row) = at.filter(|_| at != before).and_then(|at| rows.get(at)) {
            self.go_to(row.key.clone());
        }
        if !self.is_tree() || is_writing {
            return;
        }
        let [left, right] = sides.map(|key| ui.ctx.input.take_key(key));
        let (goes_back, goes_on) = if desktop.words.is_from_right() { (right, left) } else { (left, right) };
        let Some(key) = self.chosen.clone() else { return };
        let way = if goes_back { back(&rows, &key) } else { None };
        match way.or_else(|| if goes_on { on(&rows, &key) } else { None }) {
            Some(Way::Fold(key)) => _ = self.folded.insert(key),
            Some(Way::Unfold(key)) => _ = self.folded.remove(&key),
            Some(Way::Go(key)) => self.go_to(key),
            None => {}
        }
    }

    fn go_to(&mut self, key: Key) {
        self.chosen = Some(key.clone());
        self.shows = Some(key);
    }
}

/// Takes the key if it leads anywhere. At the first row the way up leads out of the list.
fn input_has(ui: &mut Ui, key: Press, at: Option<usize>, count: usize) -> bool {
    let is_out = count == 0 || at == Some(0) && key == Press::Up || at.is_none() && key == Press::Up;
    !is_out && ui.ctx.input.take_key(key)
}
