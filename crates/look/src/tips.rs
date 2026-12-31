//! Tips: what a button is, said beside it while the pointer rests there.

use std::time::{Duration, Instant};

use alovira::text::TextLayout;
use alovira::{Id, Rect, Response, TextStyle, Ui, vec2};
use plumora_surface::{Area, Layer, Look, Side};

use crate::parts::panel;
use crate::stage::Popup;

/// So long the pointer rests on a button before its tip comes.
const REST: Duration = Duration::from_millis(500);
/// The tip of the next button comes at once, if the last one was there so short a time ago.
const SOON: Duration = Duration::from_millis(400);

const TEXT: TextStyle = TextStyle::new(13.0).max_lines(6);
const LONGEST: f32 = 320.0;
/// Between the text and the edge of its panel.
const PADDING: (f32, f32) = (11.0, 7.0);
/// Around the panel, for its shadow.
const MARGIN: f32 = 8.0;
const CORNERS: f32 = 10.0;

/// The tips of one program. Only one is there at a time.
#[derive(Default)]
pub struct Tips {
    /// Of the button under the pointer.
    tip: Option<Tip>,
    /// Since when it is there.
    since: Option<Instant>,
    is_open: bool,
    closed: Option<Instant>,
    /// A button that was clicked. Whoever does that knows what it is.
    clicked: Option<Id>,
    /// Whether the button of the tip is still there.
    is_told: bool,
}

struct Tip {
    button: Id,
    popup: Popup,
    text: String,
}

impl Tips {
    /// Has to be told of every button that has one, after it is shown. `around` is what the tip must not cover.
    pub fn tell(&mut self, ui: &mut Ui, response: &Response, (on, side): (&Layer, Side), around: Rect, text: &str) {
        let is_here = |tip: &Tip| tip.button == response.id && tip.popup.on == *on;
        let was_here = self.tip.as_ref().is_some_and(is_here);
        let now = Instant::now();
        if response.held || response.clicked {
            self.clicked = Some(response.id);
        } else if !response.hovered && self.clicked == Some(response.id) {
            self.clicked = None;
        }
        if !response.hovered || self.clicked == Some(response.id) || text.is_empty() {
            if was_here {
                self.leave(now);
            }
            return;
        }
        self.is_told = true;
        let size = lines(ui, text).size + vec2(PADDING.0 + MARGIN, PADDING.1 + MARGIN) * 2.0;
        let size = (size.x.ceil() as u32, size.y.ceil() as u32);
        let popup = Popup { on: on.clone(), around, side, size, takes_clicks: false };
        if !was_here {
            self.come(now);
        }
        self.tip = Some(Tip { button: response.id, popup, text: text.to_string() });
        if let Some(rest) = self.wait(now) {
            ui.ctx.request_repaint_after(rest);
        }
    }

    /// Has to be called when a layer with such buttons is drawn: the button of the tip may be gone.
    pub fn end(&mut self, on: &Layer) {
        if self.tip.as_ref().is_some_and(|tip| tip.popup.on == *on) && !std::mem::take(&mut self.is_told) {
            self.close();
        }
    }

    /// For when something else opens, or its layer has gone.
    pub fn close(&mut self) {
        self.leave(Instant::now());
        self.closed = None;
    }

    fn come(&mut self, now: Instant) {
        let is_soon = self.closed.is_some_and(|closed| now.duration_since(closed) < SOON);
        self.is_open |= is_soon;
        self.since = Some(now);
    }

    fn leave(&mut self, now: Instant) {
        self.closed = self.is_open.then_some(now);
        self.tip = None;
        self.is_open = false;
    }

    /// How long its tip still waits.
    fn wait(&mut self, now: Instant) -> Option<Duration> {
        let rest = self.since.map_or(REST, |since| REST.saturating_sub(now.duration_since(since)));
        self.is_open |= rest.is_zero();
        (!self.is_open).then_some(rest)
    }

    /// What the program has to give as its popup, if nothing else is open.
    pub fn popup(&self) -> Option<Popup> {
        self.tip.as_ref().filter(|_| self.is_open).map(|tip| tip.popup.clone())
    }

    pub fn draw(&self, ui: &mut Ui) -> Look {
        // The pointer goes through it.
        let input = Some(Vec::new());
        let Some(tip) = &self.tip else { return Look { input, blurred: Vec::new() } };
        let ground = ui.area().shrink(MARGIN);
        panel(ui, ground, CORNERS);
        let (text, color) = (lines(ui, &tip.text), ui.surface.text());
        let place = ground.center() - text.size / 2.0;
        ui.painter().text(vec2(place.x.round(), place.y.round()), &text, color);
        Look { input, blurred: area(ground).rounded(CORNERS as i32) }
    }
}

fn lines(ui: &mut Ui, text: &str) -> std::sync::Arc<TextLayout> {
    crate::text::layout(ui, text, &TEXT, Some(LONGEST))
}

pub(crate) fn area(place: Rect) -> Area {
    let (min, size) = (place.min, place.size());
    Area::new(min.x.round() as i32, min.y.round() as i32, size.x.round() as i32, size.y.round() as i32)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{REST, SOON, Tips};

    #[test]
    fn a_tip_waits_and_the_next_one_comes_at_once() {
        let (mut tips, start) = (Tips::default(), Instant::now());
        tips.come(start);
        assert_eq!(tips.wait(start + Duration::from_millis(100)), Some(REST - Duration::from_millis(100)));
        assert_eq!(tips.wait(start + REST), None);
        let left = start + 2 * REST;
        tips.leave(left);
        assert!(!tips.is_open);
        tips.come(left + SOON / 2);
        assert_eq!(tips.wait(left + SOON / 2), None);
        tips.leave(left + SOON);
        tips.come(left + 3 * SOON);
        assert_eq!(tips.wait(left + 3 * SOON), Some(REST));
    }

    #[test]
    fn a_tip_that_never_came_makes_the_next_one_wait() {
        let (mut tips, start) = (Tips::default(), Instant::now());
        tips.come(start);
        tips.leave(start + Duration::from_millis(50));
        tips.come(start + Duration::from_millis(60));
        assert!(tips.wait(start + Duration::from_millis(60)).is_some());
    }
}
