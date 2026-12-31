//! A wallpaper on each screen. It is drawn beside the program, because a large one takes a while.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::Duration;

use alovira::{ImageId, Motion, Ui};
use plumora_base::complain;
use plumora_look::settings::{DARK, WALLPAPER};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Desktop, Program, words};

use crate::night::Night;
use crate::paper::{Paper, Pixels, ground, pixels};
use crate::sky::NEXT;

/// How often it looks whether a picture is ready.
const READY: Duration = Duration::from_millis(30);

/// More dots than this take a while, and so many times smaller is the picture before.
const LARGE: u64 = 1600 * 900;
const SMALLER: u32 = 4;

#[derive(Default)]
pub struct Desk {
    shown: HashMap<ScreenId, Shown>,
    night: Night,
}

/// What a screen shows, and what it will.
#[derive(Default)]
struct Shown {
    wanted: Option<(Paper, (u32, u32))>,
    comes: Option<Receiver<((u32, u32), Pixels)>>,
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
            keys: Keys::Never,
        };
        desktop.screens.iter().map(|screen| layer(screen.id)).collect()
    }

    fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        self.shown.retain(|id, _| desktop.screens.iter().any(|screen| screen.id == *id));
        self.night.follow(&desktop.settings);
        let dark = desktop.settings.get(&DARK);
        let now = words::now();
        let paper = Paper::of(&desktop.settings.get(&WALLPAPER), dark, (now.hour(), now.minute()));
        // Such as a photo on a disk that is not there today.
        let paper = if paper.has_gone() { Paper::Own { dark } } else { paper };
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
            Some(Ok((size, pixels))) => {
                ui.ctx.request_repaint_after(READY);
                let image = ui.ctx.add_image(size.0, size.1, pixels);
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

/// A large screen gets a small picture first, for which nobody has to wait.
fn begin(paper: Paper, size: (u32, u32)) -> Receiver<((u32, u32), Pixels)> {
    let (gives, comes) = channel();
    thread::spawn(move || {
        let is_large = u64::from(size.0) * u64::from(size.1) > LARGE && !matches!(paper, Paper::File(_));
        let small = is_large.then_some((size.0.div_ceil(SMALLER), size.1.div_ceil(SMALLER)));
        for size in small.into_iter().chain([size]) {
            let Some(pixels) = pixels(&paper, size) else {
                if !matches!(paper, Paper::Color(_)) {
                    complain!("plumora-desk: this is no picture: {paper:?}");
                }
                return;
            };
            // Nobody waits for it any more when another one is wanted.
            if gives.send((size, pixels)).is_err() {
                return;
            }
        }
    });
    comes
}
