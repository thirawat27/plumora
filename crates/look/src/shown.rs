//! What is on the screens: a layer, a popup or a window, with its picture.

use std::time::Instant;

use alovira::input::Event as Input;
use plumora_link::Frame;
use plumora_surface::{Area, Layer, LayerId, Look, OwnWindow};

use crate::desktop::Desktop;
use crate::graphics::View;
use crate::program::Program;
use crate::window::Popup;

pub(crate) enum Of {
    Layer(Layer),
    Popup(Popup),
    Window(OwnWindow),
}

pub(crate) struct Shown {
    pub(crate) of: Of,
    pub(crate) id: LayerId,
    /// Nothing before its first picture.
    pub(crate) view: Option<View>,
    /// Its picture is old.
    pub(crate) stale: bool,
    /// Whether the middle button was pressed since its last picture.
    pub(crate) middle: bool,
    /// The window manager has not said yet that the last picture is seen.
    pub(crate) waits: bool,
    /// When it has to be drawn again although nothing happens.
    pub(crate) due: Option<Instant>,
    /// When the last picture was begun, as long as something moves in it.
    pub(crate) moves: Option<Instant>,
    /// When that was sent, if something is blurred.
    pub(crate) sent: Option<Instant>,
    /// How long the last picture took, and when it was sent. Only while somebody wants to know.
    pub(crate) traced: Option<(Frame, Instant)>,
}

impl Shown {
    pub(crate) fn new(of: Of, id: LayerId) -> Self {
        Self {
            of,
            id,
            view: None,
            stale: false,
            middle: false,
            waits: false,
            due: None,
            moves: None,
            sent: None,
            traced: None,
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match &self.of {
            Of::Layer(layer) => layer.name,
            Of::Popup(_) => "popup",
            Of::Window(_) => "window",
        }
    }

    pub(crate) fn zoom(&self, program: &impl Program, desktop: &Desktop) -> f32 {
        match &self.of {
            Of::Layer(layer) => program.zoom(layer, desktop),
            Of::Popup(_) | Of::Window(_) => 1.0,
        }
    }

    pub(crate) fn feed(&mut self, inputs: impl IntoIterator<Item = Input>) {
        // Nothing can be pointed at before it is seen.
        let Some(view) = &mut self.view else { return };
        for input in inputs {
            view.ui.event(input);
        }
        self.stale = true;
    }
}

/// From the points of a program to those of the screen.
pub(crate) fn enlarged(look: Look, zoom: f32, blurs: bool) -> Look {
    let end = |at: i32| (at as f32 * zoom).round() as i32;
    let one = |area: Area| {
        let (x, y) = (end(area.x), end(area.y));
        Area::new(x, y, end(area.x + area.width) - x, end(area.y + area.height) - y)
    };
    let blurred = if blurs { look.blurred.into_iter().map(one).collect() } else { Vec::new() };
    Look { input: look.input.map(|areas| areas.into_iter().map(one).collect()), blurred }
}
