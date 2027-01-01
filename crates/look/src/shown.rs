//! What is on the screens: a layer, a popup or a window, with its picture.

use std::time::Instant;

use alovira::input::{Event as Input, Touch};
use plumora_link::Frame;
use plumora_surface::{Area, Client, KeyEvent, Layer, LayerId, Look, OwnWindow};
use plumora_words::to_say;

use crate::access::Listener;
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
    /// It takes the place of one that was seen until now.
    pub(crate) is_next: bool,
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
    /// Only while screen readers are wanted.
    pub(crate) listener: Option<Listener>,
    pub(crate) has_keys: bool,
    /// A finger or a button came up since the last picture. The next press belongs to the next picture, or the first one
    /// would never be seen on a slow computer.
    is_up: bool,
    later: Vec<Input>,
}

/// The newest first. What draws on each has to go before it.
pub(crate) fn close(all: Vec<Shown>, client: &mut Client) {
    for shown in all.into_iter().rev() {
        let id = shown.id;
        drop(shown);
        client.close(id);
    }
}

impl Shown {
    pub(crate) fn new(of: Of, id: LayerId) -> Self {
        Self {
            of,
            id,
            view: None,
            is_next: false,
            stale: false,
            middle: false,
            waits: false,
            due: None,
            moves: None,
            sent: None,
            traced: None,
            listener: None,
            has_keys: false,
            is_up: false,
            later: Vec::new(),
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match &self.of {
            Of::Layer(layer) => layer.name,
            Of::Popup(_) => "popup",
            Of::Window(_) => "window",
        }
    }

    /// For somebody who hears it.
    pub(crate) fn title(&self) -> &str {
        match &self.of {
            Of::Window(window) => &window.title,
            Of::Popup(_) => to_say("Menu"),
            Of::Layer(layer) => match layer.name {
                "plumora-bar" => to_say("Bar"),
                "plumora-desk" => to_say("Desktop"),
                "plumora-menu" => to_say("Start menu"),
                "plumora-overview" => to_say("Overview"),
                "plumora-panel" => to_say("Control panel"),
                "plumora-notices" => to_say("Notifications"),
                "plumora-lock" => to_say("Locked screens"),
                "plumora-leave" => to_say("Log out or shut down"),
                "plumora-keypad" => to_say("Keyboard on the screen"),
                "plumora-switcher" => to_say("Windows"),
                _ => "Plumora",
            },
        }
    }

    pub(crate) fn zoom(&self, program: &impl Program, desktop: &Desktop) -> f32 {
        match &self.of {
            Of::Layer(layer) => program.zoom(layer, desktop),
            Of::Popup(_) | Of::Window(_) => 1.0,
        }
    }

    pub(crate) fn hear_of_keys(&mut self, told: &KeyEvent) {
        self.has_keys = match told {
            KeyEvent::Came => true,
            KeyEvent::Left => false,
            _ => return,
        };
        if let Some(listener) = &mut self.listener {
            listener.has_keys(self.has_keys);
        }
    }

    pub(crate) fn feed(&mut self, inputs: impl IntoIterator<Item = Input>) {
        // Nothing can be pointed at before it is seen.
        let Some(view) = &mut self.view else { return };
        for input in inputs {
            let is_down = matches!(input, Input::PointerDown | Input::Touch(Touch::Down, _));
            if !self.later.is_empty() || (is_down && self.is_up) {
                self.later.push(input);
                continue;
            }
            self.is_up |= matches!(input, Input::PointerUp | Input::Touch(Touch::Up, _));
            view.ui.event(input);
        }
        self.stale = true;
    }

    /// After a picture, with what had to wait for it. Says whether there is something for another one.
    pub(crate) fn go_on(&mut self) -> bool {
        self.is_up = false;
        let later = std::mem::take(&mut self.later);
        let is_more = !later.is_empty();
        self.feed(later);
        is_more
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
