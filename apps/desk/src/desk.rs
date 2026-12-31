//! What lies behind all windows: a wallpaper on each screen, the files of the desktop folder on the first one, and a clock
//! for whoever wants it.

use std::collections::HashMap;
use std::os::fd::BorrowedFd;

use alovira::Ui;
use plumora_look::corner::{bars, free};
use plumora_look::settings::{BARS, Bar, DESKTOP_CLOCK, DESKTOP_ICONS, Hides};
use plumora_look::surface::{CarryEvent, Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Ask, Backdrop, Desktop, Popup, Program};

use crate::clock;
use crate::icons::{Icons, Room};
use crate::night::Night;

#[derive(Default)]
pub struct Desk {
    walls: HashMap<ScreenId, Backdrop>,
    night: Night,
    icons: Icons,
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
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.walls.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.night.follow(&desktop.settings);
        let light = self.walls.entry(layer.screen).or_default().show(ui, &desktop.settings);
        let place = ui.area();
        let screen = desktop.screens.iter().find(|screen| screen.id == layer.screen);
        let bars = bars(desktop.settings.get(&BARS), screen.map_or("", |screen| &screen.name));
        // This layer lies below those as well that never go away.
        let bars: Vec<Bar> = bars.into_iter().map(|bar| Bar { hides: Hides::Unused, ..bar }).collect();
        let room = free(place, &bars);
        let clock = desktop.settings.get(&DESKTOP_CLOCK).then(|| clock::draw(ui, room, light, desktop));
        let is_first = desktop.screens.first().is_none_or(|screen| screen.id == layer.screen);
        let are_wanted = desktop.settings.get(&DESKTOP_ICONS);
        self.icons.draw(ui, layer, Room { free: room, clock, light, is_theirs: is_first }, are_wanted, desktop);
        Look::default()
    }

    fn popup(&self) -> Option<Popup> {
        self.icons.popup()
    }

    fn draw_popup(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.icons.draw_menu(ui, desktop)
    }

    fn popup_closed(&mut self) {
        self.icons.close_menu();
    }

    fn asks(&mut self) -> Option<Ask> {
        self.icons.asks()
    }

    fn carried(&mut self, _: &Layer, event: CarryEvent, desktop: &mut Desktop) {
        self.icons.carried(event, desktop);
    }

    fn bell(&self) -> Option<BorrowedFd<'_>> {
        self.icons.bell()
    }

    fn listen(&mut self, _: &mut Desktop) -> bool {
        self.icons.listen()
    }
}
