//! The keyboard on the screen. It lies above the bar, and the windows make room for it.

use std::time::{Duration, Instant};

use alovira::{Rect, Ui};
use plumora_look::settings::{SCREEN_KEYS, ScreenKeys};
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, Screen, ScreenId};
use plumora_look::{ABOVE, Desktop, KEYBOARD, Keypad, button, told};

use crate::rail::area;
use crate::teller::Teller;

pub const NAME: &str = "plumora-keypad";

/// An input method that begins with the session comes first: only one program can know where somebody writes.
const SETTLED: Duration = Duration::from_secs(8);
/// From one field to the next nobody writes for a moment.
const BETWEEN: Duration = Duration::from_millis(350);

pub struct Typing {
    pad: Keypad,
    /// Where it is open, and what it takes there.
    open: Option<(ScreenId, (u32, u32), f32)>,
    /// It came because somebody began to write, and goes when they end.
    by_itself: bool,
    goes: Option<Instant>,
    began: Instant,
    follows: bool,
}

impl Default for Typing {
    fn default() -> Self {
        let (pad, began) = (Keypad::default(), Instant::now());
        Self { pad, open: None, by_itself: false, goes: None, began, follows: false }
    }
}

/// Whether it comes when somebody begins to write.
fn is_wanted(desktop: &Desktop) -> bool {
    match desktop.settings.get(&SCREEN_KEYS) {
        ScreenKeys::Tablet => desktop.is_tablet,
        ScreenKeys::Always => true,
        ScreenKeys::Never => false,
    }
}

/// Such as fcitx5: programs are told its name so. It knows where somebody writes, and nobody else can.
fn has_method() -> bool {
    std::env::var("XMODIFIERS").is_ok_and(|names| names.split('@').any(|it| it.starts_with("im=") && it != "im=none"))
}

impl Typing {
    pub fn layer(&self) -> Option<Layer> {
        let (screen, _, high) = self.open?;
        Some(Layer {
            name: NAME,
            screen,
            depth: Depth::Top,
            edges: Edges { top: false, bottom: true, left: true, right: true },
            size: (0, (high + ABOVE) as u32),
            keeps: high as i32,
            keys: Keys::Never,
        })
    }

    /// Opens it, closes it, or does whatever it is not now.
    pub fn turn(&mut self, wanted: Option<bool>, desktop: &mut Desktop) {
        if wanted.unwrap_or(self.open.is_none()) {
            (self.by_itself, self.goes) = (false, None);
            self.open(desktop);
        } else {
            self.close(desktop);
        }
    }

    fn open(&mut self, desktop: &mut Desktop) {
        let screen = desktop.used_screen().or(desktop.screens.first());
        let Some(Screen { id, size, .. }) = screen.cloned() else { return };
        let size = size.unwrap_or((1280, 800));
        self.open = Some((id, size, self.pad.high(size, desktop).ceil()));
    }

    fn close(&mut self, desktop: &mut Desktop) {
        if self.open.take().is_some() {
            self.pad.close(desktop);
            if !is_wanted(desktop) {
                self.pad.end(desktop);
            }
        }
        self.goes = None;
    }

    pub fn writes(&mut self, is: bool, desktop: &mut Desktop) {
        if !is {
            self.goes = self.open.and(self.by_itself.then(|| Instant::now() + BETWEEN));
        } else if self.open.is_some() {
            self.goes = None;
        } else if is_wanted(desktop) {
            self.by_itself = true;
            self.open(desktop);
        }
    }

    /// With every picture of a bar: whether it has to know where somebody writes.
    pub fn follow(&mut self, ui: &mut Ui, desktop: &mut Desktop) {
        if is_wanted(desktop) {
            self.pad.be_ready(desktop);
        }
        let is_wanted = is_wanted(desktop) && !has_method();
        if is_wanted == self.follows {
            return;
        }
        if let Some(rest) = SETTLED.checked_sub(self.began.elapsed()).filter(|_| is_wanted) {
            ui.ctx.request_repaint_after(rest);
            return;
        }
        self.follows = is_wanted;
        desktop.follow_writing(is_wanted);
        if !is_wanted && self.by_itself {
            self.close(desktop);
        } else if !is_wanted && self.open.is_none() {
            self.pad.end(desktop);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let nothing = Look { input: Some(Vec::new()), blurred: Vec::new() };
        let Some((screen, size, high)) = self.open else { return nothing };
        if let Some(goes) = self.goes {
            match goes.checked_duration_since(Instant::now()) {
                Some(rest) => ui.ctx.request_repaint_after(rest),
                None => {
                    self.close(desktop);
                    ui.ctx.request_repaint();
                    return nothing;
                }
            }
        }
        // Another language may have other lines of keys.
        let now = self.pad.high(size, desktop).ceil();
        if now != high {
            self.open = Some((screen, size, now));
        }
        let drawn = self.pad.show(ui, ui.area(), size, desktop);
        if drawn.closes {
            self.close(desktop);
            ui.ctx.request_repaint();
        }
        let ground = area(drawn.place);
        Look { input: Some(vec![ground]), blurred: Area::rounded(ground, drawn.corners as i32) }
    }

    /// Whether the bar has a button for it.
    pub fn has_button(&self, desktop: &Desktop) -> bool {
        self.open.is_some() || is_wanted(desktop)
    }

    pub fn button(&mut self, ui: &mut Ui, teller: &mut Teller, place: Rect, desktop: &mut Desktop) {
        let response = button(ui, NAME, place, self.open.is_some());
        let ink = ui.surface.text();
        ui.painter().icon(place.center(), 21.0, KEYBOARD, ink);
        let name = desktop.words.say("Keyboard on the screen").to_string();
        told(ui, &response, place, &name);
        teller.tell(ui, &response, place, &name);
        if response.clicked {
            self.turn(None, desktop);
        }
    }
}
