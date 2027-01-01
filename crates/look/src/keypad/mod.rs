//! A keyboard on the screen, in the layouts of the person. A key that is held has more signs to choose from.

mod cap;
mod rows;
mod signs;

use std::sync::Arc;
use std::time::{Duration, Instant};

use alovira::{Color, Rect, Sense, Ui, rect, vec2};
use plumora_base::complain;
use plumora_settings::layouts;
use plumora_surface::{Board, Held, Key, Stroke};

use crate::desktop::Desktop;
use crate::parts::panel;
use crate::told::told;
use cap::{Look, name, show_cap, show_choices};
use rows::{Page, Part, rows, shown};

/// How long a key has to be held for the other signs.
const LONG: Duration = Duration::from_millis(420);
/// Two taps on Shift within this time are for all letters that follow.
const TWICE: Duration = Duration::from_millis(400);

const CORNERS: f32 = 16.0;
const PAD: f32 = 6.0;
/// Between two keys.
const GAP: f32 = 5.0;
/// No key is wider or higher than fingers need.
const WIDE: f32 = 88.0;
const HIGH: f32 = 54.0;
const LOW: f32 = 34.0;
/// So much of the screen it takes at most.
const PART: f32 = 0.46;
/// There is always room for the signs to choose from above the first line.
pub const ABOVE: f32 = 60.0;
/// From the edge of the screen, and from what lies there.
const MARGIN: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Shift {
    #[default]
    Off,
    /// For the next letter. It has been so since then.
    Once(Instant),
    Locked,
}

/// The key on which a finger lies.
struct Pressed {
    part: Part,
    place: Rect,
    since: Instant,
    /// The other signs, as soon as they are seen, and which of them is under the finger.
    choices: Option<(Vec<(char, Stroke)>, usize)>,
    /// What other programs have to hear the end of.
    down: Option<Stroke>,
}

#[derive(Default)]
pub struct Keypad {
    board: Option<Arc<Board>>,
    /// For which layouts it was made.
    made_for: Option<(String, String)>,
    layout: usize,
    page: Page,
    shift: Shift,
    held: Held,
    pressed: Option<Pressed>,
}

/// After it has been drawn.
#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub place: Rect,
    /// How round it is.
    pub corners: f32,
    /// Somebody does not want it any more.
    pub closes: bool,
}

impl Keypad {
    /// How high it is on a screen of this size, with the room around it but without that [above](ABOVE).
    pub fn high(&mut self, screen: (u32, u32), desktop: &mut Desktop) -> f32 {
        self.follow(desktop);
        self.whole_high(screen) + 2.0 * (PAD + MARGIN)
    }

    /// Of all keys, on every page and in every language, so that nothing jumps.
    fn whole_high(&self, screen: (u32, u32)) -> f32 {
        let Some(board) = &self.board else { return 0.0 };
        let lines = (0..board.names().len()).map(|layout| rows(board, layout, Page::Letters).0.len()).max();
        let lines = lines.unwrap_or(1) as f32;
        lines * (key_high(screen.1 as f32, lines) + GAP) - GAP
    }

    /// The board has to be there for the layouts that somebody has chosen now.
    fn follow(&mut self, desktop: &mut Desktop) {
        let wanted = layouts(&desktop.settings);
        if self.made_for.as_ref() == Some(&wanted) {
            return;
        }
        self.let_go(desktop);
        let made = Board::new(&wanted.0, &wanted.1, signs::all()).or_else(|| Board::new("us", "", signs::all()));
        if made.is_none() {
            complain!("plumora: there is no keyboard on the screen without the layouts of XKB");
        }
        *self = Self { board: made.map(Arc::new), made_for: Some(wanted), ..Self::default() };
        desktop.take_board(self.board.clone());
    }

    /// From now on other programs know that there is a keyboard, although nobody sees it yet. A tablet has no other, and a
    /// window that was there before the first one may not hear of it.
    pub fn be_ready(&mut self, desktop: &mut Desktop) {
        self.follow(desktop);
    }

    /// When nobody sees it any more: no key may stay down, and the next time it begins with the letters.
    pub fn close(&mut self, desktop: &mut Desktop) {
        self.let_go(desktop);
        (self.page, self.shift, self.held) = (Page::default(), Shift::Off, Held::default());
    }

    /// There is no such keyboard any more.
    pub fn end(&mut self, desktop: &mut Desktop) {
        self.close(desktop);
        desktop.take_board(None);
        *self = Self { layout: self.layout, ..Self::default() };
    }

    fn let_go(&mut self, desktop: &mut Desktop) {
        if let Some(stroke) = self.pressed.take().and_then(|pressed| pressed.down) {
            desktop.press(stroke, false);
        }
    }

    /// At the lower edge of `room`, which has [so much](ABOVE) more than it needs. `screen` is the size for [`high`](Self::high).
    pub fn show(&mut self, ui: &mut Ui, room: Rect, screen: (u32, u32), desktop: &mut Desktop) -> Drawn {
        self.follow(desktop);
        let Some(board) = self.board.clone() else {
            return Drawn { place: Rect::from_min_size(room.min, vec2(0.0, 0.0)), corners: CORNERS, closes: true };
        };
        self.layout = self.layout.min(board.names().len().saturating_sub(1));
        let whole_high = self.whole_high(screen);
        let (rows, units) = rows(&board, self.layout, self.page);
        let high = (whole_high + GAP) / rows.len() as f32 - GAP;
        let step = ((room.width() - 2.0 * (MARGIN + PAD) + GAP) / units).min(WIDE + GAP);
        let size = vec2(units * step - GAP, whole_high);
        let at = room.max.y - MARGIN - PAD - size.y;
        let at = vec2((room.center().x - 0.5 * size.x).round(), at.round());
        let place = Rect::from_min_size(at, size).expand(PAD);
        panel(ui, place, CORNERS);
        if !ui.ctx.theme.dark {
            // White keys have to be seen on it.
            ui.painter().fill(place, CORNERS, Color::hex(0x2A_1E_5C).fade(0.07));
        }

        let mut cells = Vec::new();
        for (line, row) in rows.into_iter().enumerate() {
            let taken: f32 = row.iter().map(|cell| cell.wide).sum();
            let mut left = at.x + 0.5 * (units - taken) * step;
            for cell in row {
                let wide = cell.wide * step;
                cells.push((cell.part, rect(left, at.y + line as f32 * (high + GAP), wide - GAP, high)));
                left += wide;
            }
        }
        let mut chosen = self.follow_finger(ui, &cells, (step, place), desktop);
        for (number, (part, cell)) in cells.iter().enumerate() {
            let id = ui.name(("key", self.page, number));
            let response = ui.interact(id, *cell, Sense::Click);
            told(ui, &response, *cell, &name(part, self.shift != Shift::Off, desktop));
            // Not by a finger, but by a program that helps somebody.
            if response.clicked && self.pressed.is_none() && chosen.is_none() && !ui.ctx.input.released {
                chosen = Some(part.clone());
            }
            let look = Look {
                is_pressed: self.pressed.as_ref().is_some_and(|pressed| pressed.place == *cell),
                is_on: self.is_on(part),
                is_shifted: self.shift != Shift::Off,
                is_locked: self.shift == Shift::Locked,
                layout: board.names().get(self.layout).map_or("", String::as_str),
            };
            show_cap(ui, part, *cell, &look, desktop);
        }
        if let Some((pressed, (choices, at))) =
            self.pressed.as_ref().and_then(|pressed| Some((pressed, pressed.choices.as_ref()?)))
        {
            show_choices(ui, &choice_places(pressed.place, choices.len(), (step, place)), choices, *at);
        }
        let closes = chosen.is_some_and(|part| self.choose(&part, desktop));
        if closes {
            self.close(desktop);
        }
        Drawn { place, corners: CORNERS, closes }
    }

    fn is_on(&self, part: &Part) -> bool {
        match part {
            Part::Shift => self.shift != Shift::Off,
            Part::Ctrl => self.held.ctrl,
            Part::Alt => self.held.alt,
            _ => false,
        }
    }

    /// Says which key somebody has finished.
    fn follow_finger(
        &mut self,
        ui: &mut Ui,
        cells: &[(Part, Rect)],
        around: (f32, Rect),
        desktop: &mut Desktop,
    ) -> Option<Part> {
        let input = &ui.ctx.input;
        let (pointer, is_pressed) = (input.pointer, input.pressed);
        let (is_released, is_canceled) = (input.released, input.canceled);
        // The room between two keys belongs to the nearer one.
        let under = |pointer| cells.iter().find(|(_, place)| place.expand(0.5 * GAP + 0.01).contains(pointer));
        if is_pressed && let Some((part, place)) = pointer.and_then(under) {
            self.let_go(desktop);
            let down = stroke_of(part).map(|stroke| stroke.with(self.held).in_layout(self.layout));
            if let Some(stroke) = down {
                desktop.press(stroke, true);
            }
            self.pressed =
                Some(Pressed { part: part.clone(), place: *place, since: Instant::now(), choices: None, down });
        }
        let pressed = self.pressed.as_mut()?;
        if is_canceled {
            self.let_go(desktop);
            return None;
        }
        if let (Some(pointer), Part::Sign(_)) = (pointer, &pressed.part) {
            if let Some((choices, at)) = &mut pressed.choices {
                let places = choice_places(pressed.place, choices.len(), around);
                let far = |place: &Rect| (place.center().x - pointer.x).abs();
                let nearest =
                    (0..places.len()).min_by(|one, other| far(&places[*one]).total_cmp(&far(&places[*other])));
                *at = nearest.unwrap_or(*at);
            } else if let Some((part @ Part::Sign(_), place)) = under(pointer).filter(|(_, at)| *at != pressed.place) {
                // The finger has not found the right one at once.
                (pressed.part, pressed.place, pressed.since) = (part.clone(), *place, Instant::now());
            }
        }
        if is_released {
            let pressed = self.pressed.take()?;
            if let Some(stroke) = pressed.down {
                desktop.press(stroke, false);
                self.after_sign();
                return None;
            }
            return Some(match pressed.choices {
                Some((mut choices, at)) if at < choices.len() => Part::Sign(vec![choices.swap_remove(at)]),
                _ => pressed.part,
            });
        }
        if let (Part::Sign(signs), None) = (&pressed.part, &pressed.choices) {
            match LONG.checked_sub(pressed.since.elapsed()).filter(|rest| !rest.is_zero()) {
                Some(rest) => ui.ctx.request_repaint_after(rest),
                None => {
                    let choices = others(self.board.as_ref()?, self.layout, signs, self.shift != Shift::Off);
                    pressed.choices = (!choices.is_empty()).then_some((choices, 0));
                }
            }
        }
        None
    }

    /// What was held only for one key.
    fn after_sign(&mut self) {
        self.held = Held::default();
        if self.shift != Shift::Locked {
            self.shift = Shift::Off;
        }
    }

    /// Says whether the keyboard is to go away.
    fn choose(&mut self, part: &Part, desktop: &mut Desktop) -> bool {
        match part {
            Part::Sign(signs) => {
                if let Some((_, stroke)) = shown(signs, self.shift != Shift::Off) {
                    let stroke = stroke.with(self.held);
                    desktop.press(stroke, true);
                    desktop.press(stroke, false);
                }
                self.after_sign();
            }
            Part::Key(_) | Part::Space => {
                if let Some(stroke) = stroke_of(part) {
                    let stroke = stroke.with(self.held).in_layout(self.layout);
                    desktop.press(stroke, true);
                    desktop.press(stroke, false);
                }
                self.after_sign();
            }
            Part::Shift => {
                self.shift = match self.shift {
                    Shift::Off => Shift::Once(Instant::now()),
                    Shift::Once(since) if since.elapsed() < TWICE => Shift::Locked,
                    Shift::Once(_) | Shift::Locked => Shift::Off,
                }
            }
            Part::Ctrl => self.held.ctrl = !self.held.ctrl,
            Part::Alt => self.held.alt = !self.held.alt,
            Part::To(page) => self.page = *page,
            Part::Language => {
                let count = self.board.as_ref().map_or(1, |board| board.names().len().max(1));
                self.layout = (self.layout + 1) % count;
                self.shift = Shift::Off;
            }
            Part::Hide => return true,
        }
        false
    }
}

fn key_high(screen: f32, lines: f32) -> f32 {
    ((screen * PART - 2.0 * (PAD + MARGIN)) / lines - GAP).clamp(LOW, HIGH).floor()
}

/// Of a key that goes on for as long as a finger lies on it.
fn stroke_of(part: &Part) -> Option<Stroke> {
    match part {
        Part::Key(key) => Stroke::of(*key),
        Part::Space => Stroke::of(Key::Char(' ')),
        _ => None,
    }
}

/// What else can be chosen on a key: first what is written on a real one, then what is like it.
fn others(board: &Board, layout: usize, signs: &[(char, Stroke)], is_shifted: bool) -> Vec<(char, Stroke)> {
    let Some((sign, _)) = shown(signs, is_shifted) else { return Vec::new() };
    let mut all: Vec<(char, Stroke)> = signs.iter().skip(2).copied().collect();
    let more = signs::held(sign).into_iter().filter_map(|more| Some((more, board.stroke(layout, more)?)));
    all.extend(more);
    let mut seen = vec![sign];
    all.retain(|(sign, _)| {
        !seen.contains(sign) && !seen.is_empty() && {
            seen.push(*sign);
            true
        }
    });
    all.truncate(10);
    all
}

/// Above the key, the first of them just over it as far as there is room.
fn choice_places(key: Rect, count: usize, (step, panel): (f32, Rect)) -> Vec<Rect> {
    let wide = (step - GAP).clamp(38.0, 52.0);
    let whole = count as f32 * wide;
    let left = (key.center().x - 0.5 * wide).min(panel.max.x - PAD - whole).max(panel.min.x + PAD);
    let high = 46.0;
    (0..count).map(|number| rect(left + number as f32 * wide, key.min.y - high - 8.0, wide, high)).collect()
}

#[cfg(test)]
mod tests {
    use plumora_surface::Board;

    use super::{others, rows::shown, signs};

    #[test]
    fn a_key_that_is_held_has_what_is_on_it_and_what_is_like_it() {
        let board = Board::new("de", "", signs::all()).unwrap();
        let e = board.lines(0)[1][2].signs.clone();
        let written = |is_shifted| others(&board, 0, &e, is_shifted).iter().map(|(sign, _)| *sign).collect::<String>();
        assert_eq!([false, true].map(|is| shown(&e, is).unwrap().0), ['e', 'E']);
        assert!(written(false).starts_with("€") && written(false).contains('é'), "{}", written(false));
        assert!(written(true).contains('É') && !written(true).contains('é'));
    }
}
