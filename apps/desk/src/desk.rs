//! What lies behind all windows: a wallpaper on each screen, the files of the desktop folder on the first one, and a clock
//! for whoever wants it. The shelf at the edge of the screen belongs to it, because this program is always there.

use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::path::PathBuf;

use alovira::{Rect, Ui, vec2};
use plumora_look::corner::{bars, free};
use plumora_look::link::{Act, State, Topic};
use plumora_look::settings::{Bar, DESKTOP_CLOCK, DESKTOP_ICONS, DESKTOP_THINGS, Hides};
use plumora_look::surface::{Brought, CarryEvent, Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Ask, Backdrop, Desktop, Popup, Program};

use crate::clock;
use crate::icons::deeds::Deed;
use crate::icons::grid::Grid;
use crate::icons::{Icons, Room};
use crate::night::Night;
use crate::shelf::Shelf;
use crate::things::state::Things;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Over {
    #[default]
    Shelf,
    Icons,
    /// A screen without them.
    Other,
}

#[derive(Default)]
pub struct Desk {
    walls: HashMap<ScreenId, Backdrop>,
    night: Night,
    icons: Icons,
    shelf: Shelf,
    things: Things,
    /// What somebody has pulled out of this program last, and whether that was from the shelf.
    away: (Vec<PathBuf>, bool),
    /// Where something lay last that somebody has pulled here.
    over: Over,
}

impl Desk {
    /// The things, which lie above the icons and get what is done there first.
    fn draw_things(&mut self, ui: &mut Ui, layer: &Layer, free: Rect, desktop: &mut Desktop) {
        let did = self.things.draw(ui, desktop);
        if did.is_pressed {
            self.icons.leave(desktop);
        }
        if let Some(thing) = did.menu {
            self.icons.open_thing(ui, layer, free, thing, desktop);
        }
        if let Some(moved) = did.moved {
            self.icons.act(Deed::Things(vec![moved]), desktop);
            ui.ctx.request_repaint();
        }
    }
}

/// The settings hear which things there are now.
fn tell(icons: &mut Icons, desktop: &mut Desktop) {
    let Some(there) = icons.things().news() else { return };
    desktop.settings.set(&DESKTOP_THINGS, &there);
    let word = there.iter().map(|thing| thing.word()).collect::<Vec<_>>().join(",");
    desktop.act(Act::Set { name: DESKTOP_THINGS.name.into(), word });
}

impl Program for Desk {
    fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        let layer = |screen| Layer {
            name: "plumora-desk",
            screen,
            depth: Depth::Background,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            // It goes on below the bars.
            keeps: -1,
            // For the icons, after a click on one of them or beside them.
            keys: Keys::Clicked,
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).chain(self.shelf.layers(desktop)).collect()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if Shelf::is_strip(layer) {
            return Shelf::strip(ui.area());
        }
        if Shelf::is_of(layer) {
            return self.shelf.draw(ui, desktop);
        }
        self.walls.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.night.follow(&desktop.settings);
        let light = self.walls.entry(layer.screen).or_default().show(ui, &desktop.settings);
        let place = ui.area();
        let screen = desktop.screens.iter().find(|screen| screen.id == layer.screen);
        let bars = bars(desktop.bars(), screen.map_or("", |screen| &screen.name));
        // This layer lies below those as well that never go away.
        let bars: Vec<Bar> = bars.into_iter().map(|bar| Bar { hides: Hides::Unused, ..bar }).collect();
        let room = free(place, &bars);
        let clock = desktop.settings.get(&DESKTOP_CLOCK).then(|| clock::draw(ui, room, light, desktop));
        let is_first = desktop.screens.first().is_none_or(|screen| screen.id == layer.screen);
        let are_wanted = desktop.settings.get(&DESKTOP_ICONS);
        let mut taken: Vec<Rect> = clock.into_iter().collect();
        if is_first {
            tell(&mut self.icons, desktop);
            let things = self.icons.things();
            things.follow(desktop.settings.get(&DESKTOP_THINGS));
            taken.extend(self.things.lay(Grid::new(room, taken.clone(), desktop.words.is_from_right()), things));
        }
        let is_written = is_first && (ui.ctx.focus().is_some() || self.things.is_pulled());
        let icons = Room { free: room, taken: &taken, light, is_theirs: is_first, is_written };
        self.icons.draw(ui, layer, icons, are_wanted, desktop);
        if is_first {
            self.draw_things(ui, layer, room, desktop);
            tell(&mut self.icons, desktop);
        }
        Look::default()
    }

    fn popup(&self) -> Option<Popup> {
        self.icons.popup()
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let (things, at) = (&mut self.things, self.icons.clicked());
        let (look, does) = self.icons.draw_menu(ui, desktop, |desktop, there| things.offers(&desktop.words, there, at));
        if let Some(does) = does {
            let there = self.icons.things().there().to_vec();
            if let Some(new) = self.things.does(does, at, &there) {
                self.icons.act(Deed::Things(vec![new]), desktop);
            }
        }
        tell(&mut self.icons, desktop);
        look
    }

    fn popup_closed(&mut self) {
        self.icons.close_menu();
    }

    fn asks(&mut self) -> Option<Ask> {
        let ask = self.icons.asks();
        let is_shelf = ask.is_none();
        let ask = ask.or_else(|| self.shelf.asks());
        if is_shelf && ask == Some(Ask::Paste) {
            self.icons.forget_paste();
        }
        if let Some(Ask::Carry(carried)) = &ask {
            self.away = (carried.files.clone(), is_shelf);
        }
        ask
    }

    fn carried(&mut self, layer: &Layer, event: CarryEvent, desktop: &mut Desktop) {
        let is_first = desktop.screens.first().is_none_or(|screen| screen.id == layer.screen);
        if let CarryEvent::Over(..) = event {
            self.over = match is_first {
                _ if Shelf::is_of(layer) => Over::Shelf,
                true => Over::Icons,
                false => Over::Other,
            };
        }
        let (files, is_from_shelf) = &self.away;
        match event {
            _ if Shelf::is_of(layer) => self.shelf.carried(layer, event, files),
            CarryEvent::Dropped(x, y) if *is_from_shelf => {
                // The others show no files.
                if is_first {
                    self.icons.take_copies(files.clone(), vec2(x, y));
                }
            }
            _ if !is_first && self.over == Over::Other => {}
            _ => self.icons.carried(event, desktop),
        }
    }

    fn takes_files(&self) -> bool {
        true
    }

    fn takes_everything(&self, layer: &Layer) -> bool {
        Shelf::is_of(layer)
    }

    fn brought(&mut self, brought: Brought, desktop: &mut Desktop) {
        let (x, y) = brought.at;
        match self.over {
            Over::Shelf => self.shelf.take(brought, desktop),
            Over::Icons => self.icons.take_brought(brought.files, brought.moves, Some(vec2(x, y))),
            Over::Other => self.icons.take_brought(brought.files, brought.moves, None),
        }
    }

    fn pasted(&mut self, files: Vec<PathBuf>, is_cut: bool, _: &mut Desktop) {
        if !self.icons.take_pasted(&files, is_cut) {
            self.shelf.pasted(files);
        }
    }

    fn topics(&self) -> &[Topic] {
        self.things.topics()
    }

    fn hear(&mut self, state: State, desktop: &mut Desktop) {
        match state {
            State::Shelf => self.shelf.turn(desktop),
            state => self.things.hear(state),
        }
    }

    /// For the screen on which the shelf opens, and for its key.
    fn follows_windows(&self) -> bool {
        true
    }

    fn shows_change(&self, _: &Desktop) -> bool {
        false
    }

    fn see_windows(&mut self, desktop: &mut Desktop) {
        // A window can lie above everything now, and then nothing is drawn here.
        self.things.rest();
        self.shelf.see_windows(desktop);
    }

    fn ask_for(&mut self, what: &str, desktop: &mut Desktop) {
        if what == "shelf" {
            self.shelf.turn(desktop);
        }
    }

    fn bells(&self) -> Vec<BorrowedFd<'_>> {
        self.icons.bell().into_iter().chain(self.things.bell()).collect()
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        // Both have to hear.
        self.icons.listen() | self.things.listen()
    }
}
