//! A wallpaper on each screen. It is drawn beside the program, because a large one takes a while.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use alovira::{ImageId, Motion, Ui};
use jiff::ZonedDateTime;
use plumora_look::settings::{DARK, WALLPAPER};
use plumora_look::surface::{Depth, Edges, Layer, Look, ScreenId};
use plumora_look::{Desktop, Program};

use crate::paper::{Paper, Pixels, ground, pixels};
use crate::sky::NEXT;

/// How often it looks whether a picture is ready.
const READY: Duration = Duration::from_millis(30);

#[derive(Default)]
pub struct Desk {
    shown: HashMap<ScreenId, Shown>,
}

/// What a screen shows, and what it will.
#[derive(Default)]
struct Shown {
    wanted: Option<(Paper, (u32, u32))>,
    comes: Option<Receiver<Option<Pixels>>>,
    image: Option<ImageId>,
    /// Fades out below the new one.
    old: Option<ImageId>,
    count: u32,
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
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.shown.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        let dark = desktop.settings.get(&DARK);
        let now = ZonedDateTime::now();
        let paper = Paper::of(&desktop.settings.get(&WALLPAPER), dark, (now.hour(), now.minute()));
        if matches!(paper, Paper::Sky(_)) {
            ui.ctx.request_repaint_after(NEXT);
        }
        let place = ui.area();
        let size =
            [place.width(), place.height()].map(|long| (long * ui.ctx.pixels_per_point()).round().max(1.0) as u32);
        self.shown.entry(layer.screen).or_default().draw(ui, paper, (size[0], size[1]), dark);
        Look::default()
    }
}

impl Shown {
    fn draw(&mut self, ui: &mut Ui, paper: Paper, size: (u32, u32), dark: bool) {
        let place = ui.area();
        ui.painter().fill(place, 0.0, ground(&paper, dark));
        let wanted = Some((paper, size));
        if self.wanted != wanted {
            self.wanted.clone_from(&wanted);
            self.comes = wanted.map(|(paper, size)| begin(paper, size));
        }
        match self.comes.as_ref().map(Receiver::try_recv) {
            Some(Ok(pixels)) => {
                self.comes = None;
                let image = pixels.and_then(|it| ui.ctx.add_image(size.0, size.1, it));
                if let Some(old) = std::mem::replace(&mut self.old, self.image.take()) {
                    ui.ctx.remove_image(old);
                }
                (self.image, self.count) = (image, self.count + 1);
            }
            Some(Err(TryRecvError::Empty)) => ui.ctx.request_repaint_after(READY),
            Some(Err(TryRecvError::Disconnected)) => self.comes = None,
            None => {}
        }
        let id = ui.name(("comes", self.count));
        // The first one is there at once.
        let begins = ui.name("begins");
        let is_new = ui.ctx.get::<u32>(begins) != self.count;
        ui.ctx.set(begins, self.count);
        if is_new && self.old.is_some() {
            ui.ctx.animate(id, 0.0, Motion::SMOOTH);
        }
        let there = ui.ctx.animate(id, 1.0, Motion::SMOOTH);
        if there > 0.999
            && let Some(old) = self.old.take()
        {
            ui.ctx.remove_image(old);
        }
        if let Some(old) = self.old {
            ui.painter().image(place, 0.0, old);
        }
        if let Some(image) = self.image {
            ui.faded(there, |ui| ui.painter().image(place, 0.0, image));
        }
    }
}

fn begin(paper: Paper, size: (u32, u32)) -> Receiver<Option<Pixels>> {
    let (gives, comes) = channel();
    thread::spawn(move || {
        let pixels = pixels(&paper, size);
        if pixels.is_none() && !matches!(paper, Paper::Color(_)) {
            eprintln!("plumora-desk: this is no picture: {paper:?}");
        }
        // Nobody waits for it any more when another one is wanted.
        let _ = gives.send(pixels);
    });
    comes
}
