//! A wallpaper on a screen. It is drawn beside the program, because a large one takes a while.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use alovira::{ImageId, Motion, Ui};
use plumora_base::complain;
use plumora_settings::{DARK, Settings, WALLPAPER};
use plumora_surface::WindowPicture;

use crate::light::Light;
use crate::paper::{NEXT, Paper, Pixels, ground, pixels};

/// How soon and how late it looks whether a picture is ready. Each look draws the whole screen, which keeps a slow
/// computer from drawing the picture itself.
const SOON: Duration = Duration::from_millis(30);
const LATE: Duration = Duration::from_millis(200);

/// More dots than this take a while, and so many times smaller is the picture before.
const LARGE: u64 = 800 * 600;
const SMALLER: u32 = 4;

/// So many times smaller is one that is soft, and so many dots around each go into it.
const SOFT: u32 = 6;
const AROUND: usize = 5;
/// A picture of the windows is less soft, so that everybody still knows them.
pub(crate) const WINDOWS_SMALLER: u32 = 4;
const AROUND_WINDOWS: usize = 2;

/// A picture with its size, and how light it is.
type Comes = ((u32, u32), Pixels, Light);

/// What a screen shows, and what it will.
#[derive(Default)]
pub struct Backdrop {
    is_soft: bool,
    is_above: bool,
    wanted: Option<(Paper, (u32, u32))>,
    comes: Option<Receiver<Comes>>,
    /// When somebody began to wait for it.
    since: Option<Instant>,
    light: Light,
    image: Option<ImageId>,
    /// Fades out below the new one.
    old: Option<ImageId>,
    count: u32,
}

impl Backdrop {
    /// One that nobody looks at: it lies behind something else, and is seen as through frosted glass.
    pub fn soft() -> Self {
        Self { is_soft: true, ..Self::default() }
    }

    /// A soft one that comes above windows. They are seen until it is ready.
    pub fn above() -> Self {
        Self { is_soft: true, is_above: true, ..Self::default() }
    }

    /// The wallpaper that somebody has chosen, in all of the area. Says how light it is.
    pub fn show(&mut self, ui: &mut Ui, settings: &Settings) -> &Light {
        let dark = settings.get(&DARK);
        let now = plumora_words::now();
        let paper = Paper::of(&settings.get(&WALLPAPER), dark, (now.hour(), now.minute()));
        // Such as a photo on a disk that is not there today.
        let paper = if paper.has_gone() { Paper::Own { dark } } else { paper };
        if matches!(paper, Paper::Sky(_)) {
            ui.ctx.request_repaint_after(NEXT);
        }
        let place = ui.area();
        let smaller = if self.is_soft { SOFT as f32 } else { 1.0 };
        let size = [place.width(), place.height()]
            .map(|long| (long * ui.ctx.pixels_per_point() / smaller).round().max(1.0) as u32);
        self.draw(ui, paper, (size[0], size[1]), dark);
        &self.light
    }

    /// What was shown last, to show it small as well.
    pub fn image(&self) -> Option<ImageId> {
        self.image
    }

    fn draw(&mut self, ui: &mut Ui, paper: Paper, size: (u32, u32), dark: bool) {
        let place = ui.area();
        let ground = ground(&paper, dark);
        if !self.is_above || matches!(paper, Paper::Color(_)) {
            ui.painter().fill(place, 0.0, ground);
        }
        let wanted = Some((paper, size));
        if self.wanted != wanted {
            self.wanted.clone_from(&wanted);
            if let Some((Paper::Color(color), _)) = &wanted {
                self.light = Light::of_color(*color);
            } else if self.image.is_none() {
                self.light = Light::of_color(ground);
            }
            self.since = Some(Instant::now());
            self.comes = wanted.map(|(paper, size)| begin(paper, size, self.is_soft));
        }
        match self.comes.as_ref().map(Receiver::try_recv) {
            Some(Ok((size, pixels, light))) => {
                self.light = light;
                ui.ctx.request_repaint_after(SOON);
                let image = ui.ctx.add_image(size.0, size.1, pixels);
                if let Some(old) = std::mem::replace(&mut self.old, self.image.take()) {
                    ui.ctx.remove_image(old);
                }
                (self.image, self.count) = (image, self.count + 1);
            }
            Some(Err(TryRecvError::Empty)) => {
                ui.ctx.request_repaint_after(rest(self.since.map(|since| since.elapsed())))
            }
            Some(Err(TryRecvError::Disconnected)) => self.comes = None,
            None => {}
        }
        let id = ui.name(("comes", self.count));
        // The first one is there at once, if it hides nothing.
        let begins = ui.name("begins");
        let is_new = ui.ctx.get::<u32>(begins) != self.count;
        ui.ctx.set(begins, self.count);
        if is_new && (self.old.is_some() || self.is_above) {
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

/// Until the next look: the longer somebody has waited, the less another moment matters.
fn rest(waited: Option<Duration>) -> Duration {
    (waited.unwrap_or_default() / 4).clamp(SOON, LATE)
}

/// A large screen gets a small picture first, for which nobody has to wait.
fn begin(paper: Paper, size: (u32, u32), is_soft: bool) -> Receiver<Comes> {
    let (gives, comes) = channel();
    thread::spawn(move || {
        let is_large = u64::from(size.0) * u64::from(size.1) > LARGE && !matches!(paper, Paper::File(_));
        let small = is_large.then_some((size.0.div_ceil(SMALLER), size.1.div_ceil(SMALLER)));
        for size in small.into_iter().chain([size]) {
            let Some(mut pixels) = pixels(&paper, size) else {
                if !matches!(paper, Paper::Color(_)) {
                    complain!("plumora: this is no picture: {paper:?}");
                }
                return;
            };
            if is_soft {
                soften(&mut pixels, size, AROUND);
            }
            // Nobody waits for it any more when another one is wanted.
            let light = Light::of(&pixels, size);
            if gives.send((size, pixels, light)).is_err() {
                return;
            }
        }
    });
    comes
}

/// What is on a screen, as through frosted glass.
pub(crate) fn blur(picture: &mut WindowPicture) {
    soften(&mut picture.pixels, picture.size, AROUND_WINDOWS);
}

/// Each dot becomes what is around it, twice in both directions, so that no edge stays.
fn soften(pixels: &mut Pixels, (width, height): (u32, u32), around: usize) {
    let (width, height) = (width as usize, height as usize);
    for _ in 0..2 {
        for y in 0..height {
            soften_line(pixels, (y * width, 1), width, around);
        }
        for x in 0..width {
            soften_line(pixels, (x, width), height, around);
        }
    }
}

/// The line of dots that begins at `from`, where the next one is `step` dots away.
fn soften_line(pixels: &mut Pixels, (from, step): (usize, usize), long: usize, around: usize) {
    let line: Vec<[u8; 4]> =
        (0..long).map(|at| std::array::from_fn(|part| pixels[(from + at * step) * 4 + part])).collect();
    // What lies beyond an end is like the end.
    let dot = |at: isize| line[at.clamp(0, long as isize - 1) as usize].map(u32::from);
    let far = around as isize;
    let mut sum = [0_u32; 4];
    for at in -far..=far {
        std::iter::zip(&mut sum, dot(at)).for_each(|(sum, part)| *sum += part);
    }
    for at in 0..long {
        let place = (from + at * step) * 4;
        for (part, sum) in sum.iter().enumerate() {
            pixels[place + part] = (sum / (2 * around as u32 + 1)) as u8;
        }
        let (gone, comes) = (dot(at as isize - far), dot(at as isize + far + 1));
        for (part, sum) in sum.iter_mut().enumerate() {
            *sum = *sum + comes[part] - gone[part];
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{AROUND, LATE, SOON, rest, soften};

    #[test]
    fn it_looks_less_often_for_what_takes_long() {
        let after = |waited| rest(Some(Duration::from_millis(waited)));
        assert_eq!((after(0), after(400), after(60_000)), (SOON, Duration::from_millis(100), LATE));
        // So that two seconds need no more than about twenty pictures.
        let (mut waited, mut looks) = (Duration::ZERO, 0);
        while waited < Duration::from_secs(2) {
            waited += rest(Some(waited));
            looks += 1;
        }
        assert!(looks <= 20, "{looks}");
    }

    #[test]
    fn a_soft_picture_has_no_edges_and_the_same_colors() {
        let (width, height) = (40, 30);
        let is_white = |at: usize| at % width < width / 2;
        let mut pixels: Vec<u8> =
            (0..width * height).flat_map(|at| if is_white(at) { [255; 4] } else { [0, 0, 0, 255] }).collect();
        soften(&mut pixels, (width as u32, height as u32), AROUND);
        let row: Vec<u8> = pixels[..width * 4].iter().step_by(4).copied().collect();
        assert!((row[0], row[width - 1]) == (255, 0) && row.is_sorted_by(|one, next| one >= next));
        assert!(row.windows(2).all(|two| two[0] - two[1] < 40), "{row:?}");
        assert!(pixels.iter().skip(3).step_by(4).all(|opacity| *opacity == 255));
        // One dot is a screen too.
        soften(&mut vec![9; 4], (1, 1), AROUND);
    }
}
