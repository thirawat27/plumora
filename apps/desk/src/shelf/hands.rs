//! Choosing what lies on the shelf and pulling it out, with the pointer, a finger or the keys.

use std::ffi::{OsStr, OsString};

use alovira::input::Key;
use alovira::{Response, Ui, Vec2};
use plumora_base::complain;
use plumora_look::files::{FOLDER, of_file};
use plumora_look::programs::open;
use plumora_look::words::to_say;
use plumora_look::{Ask, Desktop, Icon, carried, open_folder};

use super::state::{Pull, Shelf};
use super::store::Item;
use crate::icons::REACH;

/// Nobody wants more programs at once.
const MOST_OPENED: usize = 20;

impl Shelf {
    /// The button or the finger on one of them. `icon` is where its picture begins.
    pub(super) fn point(&mut self, ui: &mut Ui, response: &Response, key: &OsStr, icon: Vec2, desktop: &Desktop) {
        let held = ui.ctx.input.modifiers;
        if response.pressed {
            self.pull = None;
            if held.shift {
                self.chosen.until(key, &self.store.keys());
            } else if held.ctrl {
                self.chosen.turn(key);
            } else if response.double_clicked {
                self.chosen.only(key);
                self.open_chosen(desktop);
            } else {
                let was_chosen = self.chosen.has(key);
                if !was_chosen {
                    self.chosen.only(key);
                }
                self.pull = Some(Pull { key: key.to_os_string(), was_chosen });
            }
        }
        let from = ui.ctx.input.press_origin;
        let is_pulled = self.pull.as_ref().is_some_and(|pull| pull.key == key);
        if is_pulled && Self::is_lifted(ui, response) {
            self.pull = None;
            self.take_out(ui, Some(key), from - icon);
        }
        if response.released
            && let Some(Pull { key, was_chosen: true }) = self.pull.take_if(|pull| pull.key == key)
            && !ui.ctx.input.canceled
        {
            self.chosen.only(&key);
        }
    }

    /// Whether it has been pulled far enough to come along.
    pub(super) fn is_lifted(ui: &Ui, response: &Response) -> bool {
        let from = ui.ctx.input.press_origin;
        response.held && ui.ctx.input.pointer.unwrap_or(from).distance(from) > REACH && ui.ctx.may_lift()
    }

    /// What is chosen follows the pointer into other programs, with this one on top, or without one all there is.
    pub(super) fn take_out(&mut self, ui: &Ui, first: Option<&OsStr>, held: Vec2) {
        let mut items: Vec<&Item> = self.store.items.iter().filter(|item| !self.is_missing(item)).collect();
        if let Some(first) = first {
            items.retain(|item| self.chosen.has(item.key()));
            items.sort_by_key(|item| item.key() != first);
        }
        if items.is_empty() {
            return;
        }
        let icons: Vec<Icon> = items.iter().map(|item| self.icon(item)).collect();
        let files = items.iter().map(|item| item.path.clone()).collect();
        let mut carried = carried(files, &icons, held, ui.ctx.pixels_per_point());
        // Nothing goes from its place because it was on the shelf.
        carried.stays = true;
        carried.thing = if let [item] = items[..] { item.thing() } else { None };
        self.ask = Some(Ask::Carry(carried));
        if let Some(open) = &mut self.open {
            open.is_away = true;
        }
    }

    pub(super) fn icon(&self, item: &Item) -> Icon {
        let is_folder = self.there.get(&item.path).copied().flatten().is_some_and(|is| is.is_folder);
        Icon::Drawing(if is_folder { FOLDER } else { of_file(&item.path) })
    }

    pub(super) fn is_missing(&self, item: &Item) -> bool {
        self.there.get(&item.path).is_some_and(Option::is_none)
    }

    pub(super) fn open_chosen(&mut self, desktop: &Desktop) {
        let chosen = self.store.items.iter().filter(|item| self.chosen.has(item.key()));
        for item in chosen.take(MOST_OPENED) {
            let is_folder = self.there.get(&item.path).copied().flatten().is_some_and(|is| is.is_folder);
            let opened = if is_folder { open_folder(&item.path, &desktop.programs) } else { open(&item.path) };
            if let Err(error) = opened {
                complain!("plumora-desk: {error}");
                self.wrong = Some(to_say("This could not be opened"));
            }
        }
    }

    fn copy(&mut self) {
        let chosen: Vec<&Item> = self.store.items.iter().filter(|item| self.chosen.has(item.key())).collect();
        let text = match chosen[..] {
            [] => return,
            [item] => item.text(),
            _ => None,
        };
        let files = || Ask::Copy(chosen.iter().map(|item| item.path.clone()).collect());
        self.ask = Some(text.map_or_else(files, Ask::CopyText));
    }

    /// After the buttons, which have their own Enter.
    pub(super) fn press(&mut self, ui: &mut Ui, desktop: &Desktop) {
        let input = &mut ui.ctx.input;
        let shift = input.modifiers.shift;
        let all = self.store.keys();
        if input.take_shortcut('a') {
            self.chosen.set(all.clone());
        }
        let (copies, pastes) = (input.take_shortcut('c'), input.take_shortcut('v'));
        let (opens, removes) = (input.take_key(Key::Enter), input.take_key(Key::Delete));
        let mut ways = Vec::new();
        for (key, way) in [(Key::Up, -1), (Key::Down, 1), (Key::Home, isize::MIN), (Key::End, isize::MAX)] {
            // A slow picture can hold several of them.
            while input.take_key(key) {
                ways.push(way);
            }
        }
        for way in ways {
            self.go(way, shift, &all);
        }
        if copies {
            self.copy();
        } else if pastes {
            self.ask = Some(Ask::Paste);
        }
        if opens {
            self.open_chosen(desktop);
        }
        if removes {
            let chosen = self.chosen.of(&all);
            self.remove(&chosen);
        }
        if ui.ctx.input.take_key(Key::Escape) {
            self.close();
        }
    }

    fn go(&mut self, way: isize, with_shift: bool, all: &[OsString]) {
        let Some(last) = all.len().checked_sub(1) else { return };
        let now = self.chosen.last().and_then(|key| all.iter().position(|one| one == key));
        let next = match now {
            Some(now) => now.saturating_add_signed(way).min(last),
            None if way == isize::MAX => last,
            None => 0,
        };
        if with_shift {
            self.chosen.until(&all[next], all);
        } else {
            self.chosen.only(&all[next]);
        }
        self.shows = Some(next);
    }
}
