//! The keyboard on the screen for the locked screens and the login screen. They draw it themselves: nothing else is seen
//! there.

use alovira::{Color, Icon, Rect, Ui, rect};
use plumora_settings::{SCREEN_KEYS, ScreenKeys};
use plumora_surface::ScreenId;

use crate::desktop::Desktop;
use crate::keypad::Keypad;
use crate::parts::button;
use crate::told::told;

pub const KEYBOARD: Icon =
    Icon::line("Keyboard", "M3.5 6.5H20.5V17.5H3.5ZM7 10H7.1M10.3 10H10.4M13.6 10H13.7M17 10H17.1M8 14H16");

#[derive(Default)]
pub struct DoorKeys {
    pad: Keypad,
    open: Option<ScreenId>,
    /// Somebody has opened or closed it. Until then it is there when it is needed.
    is_chosen: bool,
}

impl DoorKeys {
    pub fn is_open(&self, screen: ScreenId) -> bool {
        self.open == Some(screen)
    }

    /// Draws it below, if it is open on this screen, and says what room is left above it.
    pub fn show(&mut self, ui: &mut Ui, screen: ScreenId, desktop: &mut Desktop) -> Rect {
        let all = ui.area();
        if self.open.is_some_and(|open| !desktop.screens.iter().any(|screen| screen.id == open)) {
            (self.open, self.is_chosen) = (None, false);
        }
        let is_needed = match desktop.settings.get(&SCREEN_KEYS) {
            ScreenKeys::Tablet => desktop.is_tablet,
            ScreenKeys::Always => true,
            ScreenKeys::Never => false,
        };
        if is_needed && !self.is_chosen && self.open.is_none() {
            self.open = Some(screen);
        }
        if !self.is_open(screen) {
            return all;
        }
        let size = (all.width() as u32, all.height() as u32);
        let id = ui.name("keypad");
        let drawn = ui.at(id, all, |ui| self.pad.show(ui, ui.area(), size, desktop)).inner;
        if drawn.closes {
            self.turn(screen, desktop);
            ui.ctx.request_repaint();
            return all;
        }
        rect(all.min.x, all.min.y, all.width(), drawn.place.min.y - all.min.y)
    }

    fn turn(&mut self, screen: ScreenId, desktop: &mut Desktop) {
        self.is_chosen = true;
        if self.is_open(screen) {
            self.pad.end(desktop);
            self.open = None;
        } else {
            self.open = Some(screen);
        }
    }

    /// The button that opens it and closes it again.
    pub fn button(&mut self, ui: &mut Ui, place: Rect, ink: Color, screen: ScreenId, desktop: &mut Desktop) {
        let response = button(ui, "keyboard", place, false);
        told(ui, &response, place, desktop.words.say("Keyboard on the screen"));
        ui.painter().icon(place.center(), 22.0, KEYBOARD, ink);
        if response.clicked {
            self.turn(screen, desktop);
            ui.ctx.request_repaint();
        }
    }
}
