//! Draws the icons and their menus.

use std::ffi::OsStr;

use alovira::access::{AccessNode, Role};
use alovira::input::Key;
use alovira::{Color, Corners, Rect, Sense, Ui, Vec2};
use plumora_look::files::FOLDER;
use plumora_look::settings::Thing;
use plumora_look::surface::{Layer, Look};
use plumora_look::{Answer, Desktop, Icon, Menu, Photos, Popup, show_icon};

use super::acts::{Can, Does, Ground, Offer, of_ground, of_icons, of_orders, of_thing, of_things};
use super::files::{File, Kind};
use super::grid::Grid;
use super::hands::REACH;
use super::state::{Icons, Pull, Room, Spot};
use super::tile::{self, State, icon_of, is_photo, show_goal, show_photo};
use plumora_look::Light;

impl Icons {
    /// Draws them if they are wanted, and hears the clicks beside them on every screen.
    pub fn draw(&mut self, ui: &mut Ui, layer: &Layer, room: Room, are_wanted: bool, desktop: &mut Desktop) {
        let id = ui.name("ground");
        let area = ui.area();
        let response = ui.interact(id, area, Sense::Drag);
        if response.pressed {
            // The manager closes it only for clicks on other programs.
            self.menu = None;
        }
        if room.is_theirs {
            if are_wanted {
                self.follow(desktop);
                self.settle(desktop);
                self.lay(Grid::new(room.free, room.taken.to_vec(), desktop.words.is_from_right()));
                self.point(ui, &response, desktop);
                if self.naming.is_none() && self.menu.is_none() && !room.is_written && ui.ctx.input.focused {
                    self.press(ui, desktop);
                }
                self.show(ui, room.light, desktop);
                self.name(ui, room.free, desktop);
            } else {
                self.end();
            }
            if self.notice.as_mut().is_some_and(|notice| !notice.show(ui, room.free)) {
                self.notice = None;
            }
        }
        if response.secondary_clicked
            && let Some(at) = ui.ctx.input.pointer
        {
            self.open_menu(ui, layer, at, room, desktop);
        }
    }

    fn show(&mut self, ui: &mut Ui, light: &Light, desktop: &Desktop) {
        let mut photos = self.photos.take();
        let pixels = (tile::ICON * ui.ctx.pixels_per_point()).round() as u32;
        let is_carried =
            |name: &OsStr| self.carry.as_ref().is_some_and(|carry| carry.names.iter().any(|it| it == name));
        let pointer = ui.ctx.input.pointer.filter(|_| !ui.ctx.input.down && !ui.ctx.input.touch && self.menu.is_none());
        let hovered = pointer.and_then(|at| self.at(at)).map(|spot| spot.cell);
        let names = self.carry.as_ref().map(|carry| carry.names.as_slice()).unwrap_or_default();
        let over = self.carry.as_ref().and_then(|carry| carry.over).or(self.above);
        if let Some((over, grid)) = over.zip(self.grid.as_ref()) {
            let goal = self.goal(over).unwrap_or_default();
            if self.folder_at(over, names).is_some() || self.above.is_some() && self.is_free(grid.at(over)) {
                show_goal(ui, grid.place(grid.at(over)));
            } else {
                goal.iter().for_each(|(_, cell)| show_goal(ui, grid.place(*cell)));
            }
        }
        let is_alone = |file: &File| self.chosen.count() == 1 && self.chosen.has(&file.name);
        // The long name of the one that is chosen lies over the icon below it.
        let mut order: Vec<&Spot> = self.spots.iter().collect();
        order.sort_by_key(|spot| self.file(spot).is_some_and(is_alone));
        for spot in order {
            let is_hovered = hovered == Some(spot.cell);
            let Some(file) = self.file(spot) else {
                let count = self.seen.files.len() + 1 - self.spots.len();
                let title = desktop.words.fill("{count} more", &[("count", &count.to_string())]);
                let icon = Icon::Drawing(FOLDER);
                tile::show(
                    ui,
                    (spot.place, light),
                    "more",
                    &title,
                    State { is_hovered, ..State::default() },
                    |ui, at| {
                        show_icon(ui, at, &icon);
                    },
                );
                continue;
            };
            let state = State {
                is_chosen: self.chosen.has(&file.name),
                is_alone: is_alone(file) && self.carry.is_none(),
                is_hovered,
                is_away: is_carried(&file.name),
                is_named: self.naming.as_ref().is_some_and(|naming| naming.name == file.name),
            };
            tile::show(ui, (spot.place, light), &file.name, &file.title, state, |ui, at| {
                let path = self.path(&file.name).filter(|_| is_photo(file));
                if path.is_some() && photos.is_none() {
                    photos = self.watch.as_ref().map(|watch| Photos::new(watch.ringer()));
                }
                let is_shown = photos
                    .as_mut()
                    .zip(path)
                    .is_some_and(|(photos, path)| show_photo(ui, photos, at, (&path, file.time)));
                if !is_shown {
                    show_icon(ui, at, &icon_of(file, desktop, pixels));
                }
            });
            let id = ui.name(&file.name);
            let node = || AccessNode::new(id, Role::ListItem, spot.place, file.title.clone()).selected(state.is_chosen);
            ui.describe(node);
        }
        self.photos = photos;
        let input = &ui.ctx.input;
        if let (Pull::Around(_), true, Some(now)) = (&self.pull, input.down, input.pointer) {
            let from = input.press_origin;
            let around = Rect::from_min_max(from.min(now), from.max(now));
            if from.distance(now) > REACH {
                let accent = ui.ctx.theme.accent;
                ui.painter().fill(around, Corners::Round(6.0), accent.alpha(0.22));
                ui.painter().stroke(around, Corners::Round(6.0), 1.0, Color::WHITE.fade(0.6));
            }
        }
    }

    /// The field for the name of a file.
    fn name(&mut self, ui: &mut Ui, room: Rect, desktop: &mut Desktop) {
        let Some(name) = self.naming.as_ref().map(|naming| naming.name.clone()) else { return };
        let (enter, escape) = (ui.ctx.input.take_key(Key::Enter), ui.ctx.input.take_key(Key::Escape));
        if escape {
            self.naming = None;
        } else if enter {
            self.finish_naming(true, desktop);
        }
        let spot = self.spots.iter().find(|spot| self.file(spot).is_some_and(|file| file.name == name));
        if let (Some(naming), Some(place)) = (&mut self.naming, spot.map(|spot| spot.place)) {
            naming.show(ui, place, room, desktop);
        }
    }

    fn open_menu(&mut self, ui: &mut Ui, layer: &Layer, at: Vec2, room: Room, desktop: &Desktop) {
        self.finish_naming(false, desktop);
        self.pull = Pull::Nothing;
        let name =
            self.at(at).filter(|_| room.is_theirs).and_then(|spot| self.file(spot)).map(|file| file.name.clone());
        let words = &desktop.words;
        let items = match name {
            Some(name) => {
                if !self.chosen.has(&name) {
                    self.chosen.only(&name);
                }
                let only = self.seen.files.iter().find(|file| file.name == name);
                // The name of a program stands in its file.
                let has_name = only.is_some_and(|file| !matches!(file.kind, Kind::Program(_)));
                let is_one = self.chosen.count() == 1;
                let change = is_one && only.is_some_and(|file| self.is_shortcut(file));
                of_icons(words, Can { rename: has_name && is_one, change })
            }
            None => {
                self.chosen.clear();
                of_ground(words, self.ground(room.is_theirs))
            }
        };
        self.clicked = at;
        self.menu = Some(Menu::at(ui, layer, at, (room.free, words.is_from_right()), items));
    }

    fn ground(&self, is_theirs: bool) -> Ground {
        let has_folder = is_theirs && self.seen.folder.is_some();
        let (can_undo, can_redo) = (self.history.can_undo(), self.history.can_redo());
        Ground { has_folder, can_undo, can_redo, has_things: is_theirs }
    }

    /// The menu of a thing that was clicked.
    pub fn open_thing(&mut self, ui: &mut Ui, layer: &Layer, free: Rect, thing: Thing, desktop: &Desktop) {
        let Some(at) = ui.ctx.input.pointer else { return };
        self.leave(desktop);
        self.clicked = at;
        let words = &desktop.words;
        self.menu = Some(Menu::at(ui, layer, at, (free, words.is_from_right()), of_thing(words, thing)));
    }

    pub fn popup(&self) -> Option<Popup> {
        self.menu.as_ref().map(Menu::popup)
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
    }

    /// Also says what is to be done with the things. `offers` are those that can be there, and whether there can be one
    /// more note.
    pub fn draw_menu(
        &mut self,
        ui: &mut Ui,
        desktop: &mut Desktop,
        offers: impl FnOnce(&Desktop, &[Thing]) -> (Vec<Offer>, bool),
    ) -> (Look, Option<Does>) {
        let ground = self.ground(true);
        let Some(menu) = &mut self.menu else { return <(Look, _)>::default() };
        let (look, answer) = menu.draw(ui, desktop.words.is_from_right());
        match answer {
            Answer::Open => {}
            Answer::Closed => self.menu = None,
            Answer::Chosen(Does::Orders) => menu.fill(ui, of_orders(&desktop.words)),
            Answer::Chosen(Does::Ground) => {
                menu.fill(ui, of_ground(&desktop.words, ground));
            }
            Answer::Chosen(Does::Things) => {
                let offers = offers(desktop, self.places.things.there());
                menu.fill(ui, of_things(&desktop.words, offers));
            }
            Answer::Chosen(does @ (Does::Turn(_) | Does::NewNote)) => {
                self.menu = None;
                return (look, Some(does));
            }
            Answer::Chosen(does) => {
                self.menu = None;
                self.does(ui, does, desktop);
            }
        }
        (look, None)
    }
}
