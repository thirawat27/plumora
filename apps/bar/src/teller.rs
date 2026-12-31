//! Says what the buttons of a bar are.

use alovira::{Rect, Response, Ui};
use plumora_look::settings::Edge;
use plumora_look::surface::{Layer, Side};
use plumora_look::{Small, Tips, told};

use crate::rail::Rail;

pub struct Teller<'a> {
    pub tips: &'a mut Tips,
    pub on: &'a Layer,
    pub rail: Rail,
    pub edge: Edge,
}

impl Teller<'_> {
    /// The same for a button that stands for windows.
    pub fn tell_windows(&mut self, ui: &mut Ui, response: &Response, place: Rect, what: (&str, &[Small])) {
        told(ui, response, place, what.0);
        self.tips.tell_windows(ui, response, (self.on, side(self.edge)), self.rail.across(place), what);
    }

    /// Has to be told of every button after it is shown.
    pub fn tell(&mut self, ui: &mut Ui, response: &Response, place: Rect, text: &str) {
        told(ui, response, place, text);
        self.tips.tell(ui, response, (self.on, side(self.edge)), self.rail.across(place), text);
    }
}

/// On which side of a bar there is room.
pub fn side(edge: Edge) -> Side {
    match edge {
        Edge::Bottom => Side::Above,
        Edge::Top => Side::Below,
        Edge::Left => Side::Right,
        Edge::Right => Side::Left,
    }
}
