//! What lies behind something that takes all of the screen: the wallpaper, as through frosted glass. So the windows do
//! not disturb what is above it, also where the window manager cannot blur them.

use std::collections::HashMap;

use alovira::{Color, ImageId, Motion, Ui};
use plumora_look::surface::ScreenId;
use plumora_look::{Backdrop, Desktop};

/// Above the wallpaper, so that white letters can be read on it.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.35);

/// For each screen its own.
#[derive(Default)]
pub struct Veil(HashMap<ScreenId, Backdrop>);

impl Veil {
    /// Over all of the area. Gives the wallpaper, as soon as it is there.
    pub fn draw(&mut self, ui: &mut Ui, screen: ScreenId, desktop: &Desktop) -> Option<ImageId> {
        let backdrop = self.0.entry(screen).or_insert_with(Backdrop::above);
        backdrop.show(ui, &desktop.settings);
        let id = ui.name("veil");
        let light = ui.ctx.animate(id, 1.0, Motion::SMOOTH);
        let all = ui.area();
        ui.painter().fill(all, 0.0, DIM.fade(light));
        backdrop.image()
    }
}
