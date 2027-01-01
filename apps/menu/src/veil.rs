//! What lies behind something that takes all of the screen, as through frosted glass. So nothing disturbs what is above it,
//! also where the window manager cannot blur.

use std::collections::HashMap;

use alovira::{Color, Id, ImageId, Ui};
use plumora_look::surface::ScreenId;
use plumora_look::{Backdrop, Desktop, arrives};

/// Above the wallpaper, so that white letters can be read on it.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.35);
/// Above what is open, which is darker by itself as soon as it is blurred.
const DIM_OPEN: Color = Color::rgba(0.0, 0.0, 0.0, 0.25);

/// The wallpaper, for each screen its own.
#[derive(Default)]
pub struct Veil(HashMap<ScreenId, Backdrop>);

impl Veil {
    /// Over all of the area. Gives the wallpaper, as soon as it is there.
    pub fn draw(&mut self, ui: &mut Ui, screen: ScreenId, desktop: &Desktop) -> Option<ImageId> {
        let backdrop = self.0.entry(screen).or_insert_with(Backdrop::above);
        backdrop.show(ui, &desktop.settings);
        let light = arrives(ui, "veil");
        let all = ui.area();
        ui.painter().fill(all, 0.0, DIM.fade(light));
        backdrop.image()
    }
}

/// Everything that is open stays where it is, but is not to be looked at now. Somebody has to
/// [ask for it](Desktop::ask_for_glance) before anything else is seen on the screen.
pub fn behind(ui: &mut Ui, screen: ScreenId, desktop: &mut Desktop) {
    let id = Id::new("what is open behind this");
    if let Some(seen) = desktop.glance(screen) {
        let image = ui.ctx.add_image(seen.size.0, seen.size.1, seen.pixels);
        ui.ctx.set(id, image);
    }
    let all = ui.area();
    let there = arrives(ui, "behind");
    if let Some(image) = ui.ctx.get::<Option<ImageId>>(id) {
        ui.faded(there, |ui| ui.painter().image(all, 0.0, image));
    }
    ui.painter().fill(all, 0.0, DIM_OPEN.fade(there));
}

/// The same for a layer that asks for it by itself. Says whether its first picture is over, which is an empty one.
pub fn is_behind(ui: &mut Ui, screen: ScreenId, desktop: &mut Desktop) -> bool {
    let asked = Id::new("has asked what is open");
    if !ui.ctx.get::<bool>(asked) {
        ui.ctx.set(asked, true);
        desktop.ask_for_glance(screen);
        ui.ctx.request_repaint();
        return false;
    }
    behind(ui, screen, desktop);
    true
}
