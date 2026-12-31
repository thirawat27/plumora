//! Tips: what a button is, said beside it while the pointer rests there. One that stands for windows shows them.

use std::time::{Duration, Instant};

use alovira::text::TextLayout;
use alovira::{Id, Rect, Response, TextStyle, Ui, vec2};
use plumora_surface::{Area, Layer, Look, Side, WindowId, Wish};

use crate::desktop::Desktop;
use crate::parts::panel;
use crate::previews::{self, Small};
use crate::stage::Popup;

/// So long the pointer rests on a button before its tip comes.
const REST: Duration = Duration::from_millis(500);
/// The tip of the next button comes at once, if the last one was there so short a time ago.
const SOON: Duration = Duration::from_millis(400);

/// So long windows stay, for the way from the button to them.
const WAY: Duration = Duration::from_millis(300);

const TEXT: TextStyle = TextStyle::new(13.0).max_lines(6);
const LONGEST: f32 = 320.0;
/// Between the text and the edge of its panel.
const PADDING: (f32, f32) = (11.0, 7.0);
/// Around the panel, for its shadow.
const MARGIN: f32 = 8.0;
const CORNERS: f32 = 10.0;
const WINDOWS_CORNERS: f32 = 18.0;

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
    /// The pointer is on the windows that are shown.
    is_inside: bool,
    /// Since when it is neither there nor on the button.
    left: Option<Instant>,
    /// Whether the button of the tip is still there.
    is_told: bool,
}

struct Tip {
    button: Id,
    popup: Popup,
    what: What,
}

enum What {
    Text(String),
    Windows(Vec<Small>),
}

impl Tips {
    /// Has to be told of every button that has one, after it is shown. `around` is what the tip must not cover.
    pub fn tell(&mut self, ui: &mut Ui, response: &Response, on: (&Layer, Side), around: Rect, text: &str) {
        self.tell_windows(ui, response, on, around, (text, &[]));
    }

    /// The same for a button that stands for windows. If there is no room for them the text says what they are.
    pub fn tell_windows(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        (on, side): (&Layer, Side),
        around: Rect,
        (text, windows): (&str, &[Small]),
    ) {
        let is_here = |tip: &Tip| tip.button == response.id && tip.popup.on == *on;
        let was_here = self.tip.as_ref().is_some_and(is_here);
        let now = Instant::now();
        if response.held || response.clicked {
            self.clicked = Some(response.id);
        } else if !response.hovered && self.clicked == Some(response.id) {
            self.clicked = None;
        }
        let has_windows = !windows.is_empty() && has_room(ui.area(), windows.len(), side);
        let is_wanted = self.clicked != Some(response.id) && (has_windows || !text.is_empty());
        if response.hovered {
            self.left = None;
        } else if is_wanted && was_here && has_windows && self.is_open {
            if let Some(rest) = self.way(now) {
                ui.ctx.request_repaint_after(rest);
            } else if !self.is_inside {
                return self.leave(now);
            }
        }
        if !is_wanted || !response.hovered && !(was_here && has_windows && self.is_open) {
            if was_here {
                self.leave(now);
            }
            return;
        }
        self.is_told = true;
        let inner = if has_windows {
            previews::size(windows.len(), previews::is_column(side))
        } else {
            lines(ui, text).size + vec2(PADDING.0, PADDING.1) * 2.0
        };
        let size = inner + vec2(MARGIN, MARGIN) * 2.0;
        let size = (size.x.ceil() as u32, size.y.ceil() as u32);
        let popup = Popup { on: on.clone(), around, side, size, takes_clicks: false };
        if !was_here {
            self.come(now);
        }
        let what = if has_windows { What::Windows(windows.to_vec()) } else { What::Text(text.to_string()) };
        self.tip = Some(Tip { button: response.id, popup, what });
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
        (self.since, self.is_inside) = (Some(now), false);
    }

    fn leave(&mut self, now: Instant) {
        self.closed = self.is_open.then_some(now);
        self.tip = None;
        (self.is_open, self.is_inside, self.left) = (false, false, None);
    }

    /// How long windows still stay when the pointer is neither on them nor on their button.
    fn way(&mut self, now: Instant) -> Option<Duration> {
        if self.is_inside {
            return None;
        }
        let left = *self.left.get_or_insert(now);
        Some(WAY.saturating_sub(now.duration_since(left))).filter(|rest| !rest.is_zero())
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

    /// Whether the pointer is on something that belongs to this layer.
    pub fn holds(&self, layer: &Layer) -> bool {
        (self.is_inside || self.left.is_some()) && self.tip.as_ref().is_some_and(|tip| tip.popup.on == *layer)
    }

    /// Says what somebody wants from a window that is shown.
    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> (Look, Option<(WindowId, Wish)>) {
        if let Some(Tip { what: What::Windows(_), .. }) = &self.tip {
            return self.draw_windows(ui, desktop);
        }
        (self.draw_text(ui), None)
    }

    fn draw_windows(&mut self, ui: &mut Ui, desktop: &mut Desktop) -> (Look, Option<(WindowId, Wish)>) {
        let now = Instant::now();
        let was_inside = std::mem::replace(&mut self.is_inside, ui.ctx.input.pointer.is_some());
        if self.is_inside {
            self.left = None;
        } else if was_inside || self.left.is_some() {
            match self.way(now) {
                Some(rest) => ui.ctx.request_repaint_after(rest),
                None => {
                    self.leave(now);
                    return (Look::default(), None);
                }
            }
        }
        let Some(Tip { what: What::Windows(all), popup, .. }) = &self.tip else { return (Look::default(), None) };
        let ground = ui.area().shrink(MARGIN);
        panel(ui, ground, WINDOWS_CORNERS);
        let wish = previews::draw(ui, ground, (all, previews::is_column(popup.side)), desktop);
        if matches!(wish, Some((_, Wish::Use))) {
            self.close();
        }
        (Look { input: None, blurred: area(ground).rounded(WINDOWS_CORNERS as i32) }, wish)
    }

    fn draw_text(&self, ui: &mut Ui) -> Look {
        // The pointer goes through it.
        let input = Some(Vec::new());
        let Some(Tip { what: What::Text(text), .. }) = &self.tip else { return Look { input, blurred: Vec::new() } };
        let ground = ui.area().shrink(MARGIN);
        panel(ui, ground, CORNERS);
        let (text, color) = (lines(ui, text), ui.surface.text());
        let place = ground.center() - text.size / 2.0;
        ui.painter().text(vec2(place.x.round(), place.y.round()), &text, color);
        Look { input, blurred: area(ground).rounded(CORNERS as i32) }
    }
}

/// Whether so many windows fit beside each other.
fn has_room(layer: Rect, count: usize, side: Side) -> bool {
    let (size, room) = (previews::size(count, previews::is_column(side)) + vec2(MARGIN, MARGIN) * 2.0, layer.size());
    if previews::is_column(side) { size.y <= room.y } else { size.x <= room.x }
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
