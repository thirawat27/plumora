//! Pictures that somebody has made, such as photos. Somebody else reads them, as a large one takes its time, and only
//! those that were seen last stay.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use alovira::{ImageId, Rect, Ui, vec2};

use crate::pictures::fitted;

/// Which file it is, when it was changed last, and how large it is shown in pixels.
type Key = (PathBuf, Option<SystemTime>, u32);
type Pixels = ((u32, u32), Vec<u8>);

pub struct Photos {
    known: HashMap<Key, Known>,
    wanted: Arc<Wanted>,
    comes: Receiver<(Key, Option<Pixels>)>,
    /// Of all pixels that are kept.
    bytes: usize,
    /// How often was drawn.
    turn: u64,
}

/// What has become of a photo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    At(Rect),
    Later,
    Nothing,
}

#[derive(Default)]
struct Known {
    photo: State,
    /// When it was seen last.
    turn: u64,
}

#[derive(Default)]
enum State {
    /// Somebody reads it.
    #[default]
    Waits,
    Read(Pixels),
    Shown((u32, u32), ImageId),
    /// It is no picture.
    Nothing,
}

#[derive(Default)]
struct Wanted {
    /// The last one comes first, as somebody looks at it now. Nothing when nobody wants any more.
    all: Mutex<Option<Vec<Key>>>,
    more: Condvar,
}

/// More bytes of pixels are not kept.
const MOST: usize = 192 << 20;
/// What was asked for longer ago is not seen any more.
const WAITING: usize = 400;

impl Photos {
    /// Somebody else calls `ring` whenever one has come. Then it has to be drawn again.
    pub fn new(ring: impl Fn() + Send + 'static) -> Self {
        let wanted = Arc::new(Wanted { all: Mutex::new(Some(Vec::new())), more: Condvar::new() });
        let (tell, comes) = channel();
        let asked = Arc::clone(&wanted);
        // Without it there are no photos, but everything else.
        _ = thread::Builder::new().name("photos".into()).spawn(move || read(&asked, &tell, &ring));
        Self { known: HashMap::new(), wanted, comes, bytes: 0, turn: 0 }
    }

    /// Draws it as large as there is room, in the middle, and says where that was. Nothing while it is read, and when it
    /// is no picture.
    pub fn show(&mut self, ui: &mut Ui, place: Rect, corners: f32, (path, time): (&Path, Option<SystemTime>)) -> Seen {
        self.take(ui);
        let most = (place.width().max(place.height()) * ui.ctx.pixels_per_point()).round().max(1.0) as u32;
        let key = (path.to_path_buf(), time, most);
        let turn = self.turn;
        let wanted = &self.wanted;
        let known = self.known.entry(key.clone()).or_insert_with(|| {
            let mut all = wanted.all.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(all) = all.as_mut() {
                all.push(key);
            }
            wanted.more.notify_one();
            Known::default()
        });
        known.turn = turn;
        if let State::Read(((wide, high), rgba)) = &mut known.photo {
            let size = (*wide, *high);
            let image = ui.ctx.add_image(size.0, size.1, std::mem::take(rgba));
            known.photo = image.map_or(State::Nothing, |image| State::Shown(size, image));
        }
        match known.photo {
            State::Shown((wide, high), image) => {
                let (wide, high) = (wide as f32, high as f32);
                let scale = (place.width() / wide).min(place.height() / high);
                let at = Rect::from_center_size(place.center(), vec2(wide, high) * scale);
                ui.painter().image(at, corners, image);
                Seen::At(at)
            }
            State::Nothing => Seen::Nothing,
            State::Waits | State::Read(_) => Seen::Later,
        }
    }

    /// Takes what has come, and lets go of what nobody has seen for long.
    fn take(&mut self, ui: &mut Ui) {
        self.turn += 1;
        for (key, photo) in self.comes.try_iter() {
            self.bytes += photo.as_ref().map_or(0, |(_, rgba)| rgba.len());
            let known = self.known.entry(key).or_default();
            known.photo = photo.map_or(State::Nothing, State::Read);
        }
        if self.bytes > MOST {
            let mut turns: Vec<u64> = self.known.values().map(|known| known.turn).collect();
            turns.sort_unstable();
            let middle = turns[turns.len() / 2];
            let bytes = &mut self.bytes;
            self.known.retain(|_, known| {
                // What is on the screen now was seen only some turns ago.
                if known.turn > middle || matches!(known.photo, State::Waits) {
                    return true;
                }
                match &known.photo {
                    State::Shown((wide, high), image) => {
                        *bytes -= *wide as usize * *high as usize * 4;
                        ui.ctx.remove_image(*image);
                    }
                    State::Read((_, rgba)) => *bytes -= rgba.len(),
                    State::Waits | State::Nothing => {}
                }
                false
            });
        }
        let mut all = self.wanted.all.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(all) = all.as_mut().filter(|all| all.len() > WAITING) {
            // Somebody has gone past them, and asks again when they come back.
            for key in all.drain(..all.len() - WAITING / 2) {
                self.known.remove(&key);
            }
        }
    }
}

impl Drop for Photos {
    fn drop(&mut self) {
        *self.wanted.all.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.wanted.more.notify_all();
    }
}

fn read(wanted: &Wanted, tell: &Sender<(Key, Option<Pixels>)>, ring: &dyn Fn()) {
    loop {
        let mut all = wanted.all.lock().unwrap_or_else(PoisonError::into_inner);
        let key = loop {
            match all.as_mut().map(Vec::pop) {
                None => return,
                Some(Some(key)) => break key,
                Some(None) => all = wanted.more.wait(all).unwrap_or_else(PoisonError::into_inner),
            }
        };
        drop(all);
        // A broken file must not end it for all others.
        let photo = catch_unwind(AssertUnwindSafe(|| fitted(&key.0, key.2))).ok().flatten();
        if tell.send((key, photo)).is_err() {
            return;
        }
        ring();
    }
}
