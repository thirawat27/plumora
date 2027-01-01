//! What the keys do with the files. Nothing needs a pointer.

use alovira::Ui;
use alovira::input::Key;
use plumora_look::Desktop;

use crate::does::Does;
use crate::does::Which;
use crate::state::Files;

/// What was typed so long ago, in seconds, does not belong to the same name.
const PAUSE: f64 = 1.0;

impl Files {
    pub fn press(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        let writes = self.seen().naming.is_some()
            || matches!(self.typing, Some(crate::state::Typing::Path(_) | crate::state::Typing::Search(_, true)));
        let does = if writes { None } else { self.wanted(ui, desktop) };
        // These count wherever somebody is.
        let function = desktop.function.take();
        let does = does.or(match function {
            Some(2) => Some(Does::Rename),
            Some(3) => Some(Does::TwoSides),
            Some(4 | 6) => Some(Does::Path),
            Some(5) => Some(Does::Again),
            Some(7) => Some(Does::Aside),
            Some(9) => Some(Does::Side),
            Some(10) => Some(Does::Menu(Which::Main)),
            _ => None,
        });
        match does {
            Some(Does::Menu(Which::Main)) => {
                let pane = self.seen();
                let marked = pane.marked().and_then(|entry| pane.at(&entry.key));
                let spot = pane.spots.iter().find(|(at, _)| Some(*at) == marked).map(|(_, place)| *place);
                let at = spot.map_or(ui.area().center(), |place| place.center());
                self.open_menu_at(ui, at, ui.area(), desktop);
            }
            Some(does) => {
                let time = ui.ctx.time();
                ui.ctx.set_focus(None);
                self.does(does, time, desktop);
            }
            None => {}
        }
    }

    fn wanted(&mut self, ui: &mut Ui, desktop: &Desktop) -> Option<Does> {
        let time = ui.ctx.time();
        let is_mirrored = desktop.words.is_from_right();
        let has_focus = ui.ctx.focus().is_some();
        let input = &mut ui.ctx.input;
        let (shift, alt) = (input.modifiers.shift, input.modifiers.alt);
        let shortcuts = [
            ('c', Does::Copy),
            ('x', Does::Cut),
            ('v', Does::Paste),
            ('a', Does::All),
            ('z', if shift { Does::Redo } else { Does::Undo }),
            ('y', Does::Redo),
            ('n', if shift { Does::NewFolder } else { Does::Window }),
            ('t', Does::NewTab),
            ('w', Does::CloseTab),
            ('f', Does::Search),
            ('l', Does::Path),
            ('h', Does::Hidden),
            ('r', Does::Again),
            ('i', Does::About),
            ('1', Does::AsList(false)),
            ('2', Does::AsList(true)),
        ];
        for (sign, does) in shortcuts {
            if input.take_shortcut(sign) {
                return Some(does);
            }
        }
        if input.modifiers.ctrl {
            let (back, next) = (input.take_key(Key::PageUp), input.take_key(Key::PageDown));
            if back || next {
                return Some(Does::NextTab { is_back: back });
            }
        }
        if alt {
            let (left, right) = (input.take_key(Key::Left), input.take_key(Key::Right));
            let (back, on) = if is_mirrored { (right, left) } else { (left, right) };
            let ways = [
                (back, Does::Back),
                (on, Does::On),
                (input.take_key(Key::Up), Does::Up),
                (input.take_key(Key::Down), Does::Open),
                (input.take_key(Key::Enter), Does::About),
            ];
            return ways.into_iter().find(|(is, _)| *is).map(|(_, does)| does);
        }
        if has_focus {
            // Then the other keys belong to the button that has it.
            if input.take_key(Key::Escape) {
                ui.ctx.set_focus(None);
            }
            return None;
        }
        // With two sides this key goes from one to the other, as in every program that has them.
        if self.other().is_some() && !shift && input.take_key(Key::Tab) {
            return Some(Does::OtherSide);
        }
        let keys = [
            (Key::Enter, Does::Open),
            (Key::Backspace, Does::Up),
            (Key::Delete, if shift { Does::Erase } else { Does::Trash }),
            (Key::Space, Does::Preview),
        ];
        for (key, does) in keys {
            if input.take_key(key) {
                // Somebody types a name that has a space in it. It stands among the letters already.
                let (typed, last) = &self.seen().typed;
                let is_typing = !typed.is_empty() && time - last < PAUSE || !input.text.trim().is_empty();
                if key == Key::Space && is_typing {
                    break;
                }
                input.text.clear();
                return Some(does);
            }
        }
        if input.take_key(Key::Escape) {
            let pane = self.pane();
            if pane.chosen.count() == 0 && matches!(pane.place, crate::entry::Place::Found(..)) {
                return pane.above().map(Does::Go);
            }
            pane.chosen.clear();
            self.cut.clear();
        }
        self.walk(ui, is_mirrored);
        self.spell(&std::mem::take(&mut ui.ctx.input.text), time);
        None
    }

    /// The arrows go from one file to the next.
    fn walk(&mut self, ui: &mut Ui, is_mirrored: bool) {
        let high = ui.area().height();
        let is_list = self.view.is_list;
        let input = &mut ui.ctx.input;
        let shift = input.modifiers.shift;
        let pane = self.pane();
        let (count, columns) = (pane.list.len() as isize, pane.columns as isize);
        let rows = ((high - 150.0) / if is_list { crate::show::ROW } else { 124.0 }).max(1.0) as isize;
        let side = if is_mirrored { -1 } else { 1 };
        let mut ways = vec![
            (Key::Up, -columns),
            (Key::Down, columns),
            (Key::PageUp, -rows * columns),
            (Key::PageDown, rows * columns),
            (Key::Home, -count),
            (Key::End, count),
        ];
        if !is_list {
            ways.extend([(Key::Left, -side), (Key::Right, side)]);
        }
        for (key, step) in ways {
            while input.take_key(key) {
                if count == 0 {
                    continue;
                }
                let from = pane.marked().and_then(|entry| pane.at(&entry.key)).map(|at| at as isize);
                let to = match from {
                    // In the last row the way down leads to the last one.
                    Some(from) if step.abs() == columns && columns > 1 => {
                        let to = from + step;
                        let is_last_row = from / columns == (count - 1) / columns;
                        if to < 0 || to >= count && is_last_row { from } else { to.min(count - 1) }
                    }
                    Some(from) => (from + step).clamp(0, count - 1),
                    None if key == Key::End => count - 1,
                    None => 0,
                };
                let to = pane.list[to as usize].key.clone();
                if shift {
                    pane.chosen.until(&to, &pane.keys());
                } else {
                    pane.chosen.only(&to);
                }
                pane.shows = Some(to);
            }
        }
    }

    /// Goes to the file whose name begins with what is typed.
    fn spell(&mut self, text: &str, time: f64) {
        let pane = self.pane();
        if text.trim().is_empty() && pane.typed.0.is_empty() || text.is_empty() {
            return;
        }
        let before = if time - pane.typed.1 < PAUSE { std::mem::take(&mut pane.typed.0) } else { String::new() };
        pane.typed = (before + &text.to_lowercase(), time);
        let found = pane.list.iter().find(|entry| entry.title.to_lowercase().starts_with(&pane.typed.0));
        if let Some(key) = found.map(|entry| entry.key.clone()) {
            pane.chosen.only(&key);
            pane.shows = Some(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use alovira::context::Viewport;
    use alovira::input::{Event, Key};
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, vec2};
    use plumora_look::Desktop;

    use crate::state::Files;
    use crate::testing::Disk;

    fn wait(files: &mut Files, count: usize) {
        let begun = Instant::now();
        while files.seen().list.len() < count {
            assert!(begun.elapsed() < Duration::from_secs(10), "the files never came");
            std::thread::sleep(Duration::from_millis(5));
            let view = files.view;
            files.pane().follow(view);
        }
    }

    #[test]
    fn a_name_with_a_space_in_it_can_be_typed() {
        let disk = Disk::new("spell");
        for name in ["note 1", "note 2"] {
            std::fs::write(disk.path(name), "").unwrap();
        }
        let (mut desktop, mut ctx) = (Desktop::new(&[]), Context::new(TextEngine::new()));
        // Fast and slow: some of it comes in one picture, or each letter in its own.
        for parts in [vec!["note 2"], vec!["note", " ", "2"], vec!["note ", "2"]] {
            let mut files = Files::new(vec![disk.0.clone()], &[], Vec::new()).unwrap();
            wait(&mut files, 2);
            for (at, part) in parts.iter().enumerate() {
                let keys = part.contains(' ').then_some(Event::Key(Key::Space));
                let events: Vec<Event> = keys.into_iter().chain([Event::Text(part.to_string())]).collect();
                ctx.run(Viewport::new(vec2(600.0, 400.0), 1.0), 0.1 * at as f64, events, |ctx| {
                    Ui::root(ctx, |ui| files.press(ui, &mut desktop));
                });
            }
            assert_eq!(files.seen().only().map(|only| only.title.as_str()), Some("note 2"), "{parts:?}");
            assert!(files.dialog.is_none());
        }
    }

    #[test]
    fn the_keys_go_on_from_what_is_chosen() {
        let disk = Disk::new("marked");
        for name in ["a", "b", "c"] {
            std::fs::write(disk.path(name), "").unwrap();
        }
        let mut files = Files::new(vec![disk.0.clone()], &[disk.path("b")], Vec::new()).unwrap();
        wait(&mut files, 3);
        let marked = |files: &Files| files.seen().marked().map(|entry| entry.title.clone());
        // Nobody has touched it: it was asked for, as the folder from which somebody comes back.
        assert_eq!(marked(&files).as_deref(), Some("b"));
        let pane = files.pane();
        pane.chosen.only("c".as_ref());
        pane.chosen.set(["a".into()]);
        assert_eq!(marked(&files).as_deref(), Some("a"));
        files.open_preview();
        assert!(files.dialog.is_some());
    }
}
