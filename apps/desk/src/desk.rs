//! A wallpaper on each screen.

use std::collections::HashMap;

use alovira::Ui;
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Backdrop, Desktop, Program};

use crate::night::Night;

#[derive(Default)]
pub struct Desk {
    shown: HashMap<ScreenId, Backdrop>,
    night: Night,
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
            keys: Keys::Never,
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.shown.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.night.follow(&desktop.settings);
        self.shown.entry(layer.screen).or_default().show(ui, &desktop.settings);
        Look::default()
    }
}
