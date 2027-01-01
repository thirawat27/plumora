//! The panel on which somebody leaves: when it is open, what the keys do on it, and who is told what comes of it.

use std::time::Instant;

use alovira::input::Key;
use alovira::{Rect, Ui};
use plumora_look::link::{
    Act, CrashAct, Leave, LeaveAct, NotLeft, SessionAct, State, Ways, WhyNot, ask_session, own_session,
};
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId, Wish};
use plumora_look::{Desktop, edged, rise};

use crate::leave::{Does, Stage, Step, choices, way};
use crate::leave_view::{self as view, CORNERS, Sheet};
use crate::veil::Veil;

pub const NAME: &str = "plumora-leave";

#[derive(Default)]
pub struct Leaving {
    open: Option<Open>,
    ways: Ways,
    /// The number of the last look for them.
    look: u32,
    /// What the computer was asked for. It may still say no.
    goes: Option<Leave>,
    /// When it was on the screen for the last time.
    closed: Option<Instant>,
}

struct Open {
    screen: Option<ScreenId>,
    stage: Stage,
    /// By the arrow keys, counted over everything that can be chosen now.
    marked: usize,
    /// Of the edged, as it was drawn the last time.
    high: f32,
    veil: Veil,
}

impl Leaving {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Lets somebody choose, with the mark on this one.
    pub fn show(&mut self, marked: Option<Leave>, screen: Option<ScreenId>, desktop: &mut Desktop) {
        // Another disc may be written since the last time.
        self.look = self.look.wrapping_add(1).max(1);
        self.goes = None;
        desktop.act(Act::Leaving(LeaveAct::Look(self.look)));
        let marked = marked.and_then(|leave| choices(&self.ways).iter().position(|it| *it == leave)).unwrap_or(0);
        let screen = screen.or(desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id));
        self.open = Some(Open { screen, stage: Stage::Choose, marked, high: 0.0, veil: Veil::default() });
    }

    /// Begins with it at once.
    fn begin(&mut self, leave: Leave, desktop: &mut Desktop) {
        self.show(None, None, desktop);
        self.choose(leave, desktop);
    }

    pub fn close(&mut self) {
        self.closed = self.open.take().map(|_| Instant::now()).or(self.closed);
    }

    pub fn closed(&self) -> Option<Instant> {
        self.closed
    }

    /// Says whether it was for this panel.
    pub fn hear(&mut self, state: &State, desktop: &mut Desktop) -> bool {
        match state {
            State::Leave(None) if self.is_open() => self.close(),
            State::Leave(None) => self.show(None, None, desktop),
            State::Leave(Some(leave)) => self.begin(*leave, desktop),
            State::Ways(ways) => {
                self.ways = ways.clone();
                if let Some(failed) = ways.failed.filter(|failed| self.goes == Some(failed.leave)) {
                    self.fail(failed, desktop);
                }
            }
            _ => return false,
        }
        true
    }

    fn fail(&mut self, failed: NotLeft, desktop: &mut Desktop) {
        if self.open.is_none() {
            self.show(None, None, desktop);
        }
        self.goes = None;
        if let Some(open) = &mut self.open {
            (open.stage, open.marked) = (Stage::Failed(failed), 0);
        }
    }

    fn is_known(&self) -> bool {
        self.ways.look == self.look
    }

    fn choose(&mut self, leave: Leave, desktop: &mut Desktop) {
        let is_known = self.is_known();
        let Some(open) = &mut self.open else { return };
        let step = open.stage.choose(leave, (&self.ways, is_known), &desktop.windows, Instant::now());
        // Whoever presses Enter without a thought stays.
        open.marked = 0;
        self.take(step, desktop);
    }

    fn take(&mut self, step: Option<Step>, desktop: &mut Desktop) {
        match step {
            None => {}
            Some(Step::Close(windows)) => {
                // First, so that nobody hears of a program that breaks on the way out.
                desktop.act(Act::Crash(CrashAct::Leaving));
                windows.into_iter().for_each(|window| desktop.wish(window, Wish::Close));
            }
            Some(Step::Go { leave, .. }) if leave.is_of_session() => {
                let act = if leave == Leave::Lock { SessionAct::Lock { away: false } } else { SessionAct::End };
                let asked = own_session().and_then(|place| ask_session(&place, act).map_err(|error| error.to_string()));
                match asked {
                    // Nobody wants to see it when the screens are open again.
                    Ok(()) if leave == Leave::Lock => self.close(),
                    Ok(()) => {}
                    Err(error) => {
                        plumora_base::complain!("plumora-menu: {leave:?} is not possible: {error}");
                        self.fail(NotLeft { leave, why: WhyNot::Other }, desktop);
                    }
                }
            }
            Some(Step::Go { leave, anyway }) => {
                if !desktop.act(Act::Leaving(LeaveAct::Go { leave, anyway })) {
                    return self.fail(NotLeft { leave, why: WhyNot::Other }, desktop);
                }
                self.goes = Some(leave);
                // Nothing may lie over the window that asks for a password, and nobody wants to see it after the sleep.
                if !leave.ends_programs() || anyway || way(&self.ways, leave) != Some(false) {
                    self.close();
                }
            }
        }
    }

    pub fn layers(&self, desktop: &Desktop) -> Vec<Layer> {
        self.open.as_ref().map(|open| over_all(NAME, open.screen, desktop)).unwrap_or_default()
    }

    pub fn draw(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        if let Some(open) = &mut self.open {
            open.veil.draw(ui, layer.screen, desktop);
        }
        rise(ui, |ui| self.draw_panel(layer, ui, desktop))
    }

    fn draw_panel(&mut self, layer: &Layer, ui: &mut Ui, desktop: &mut Desktop) -> Look {
        let all = ui.area();
        if layer.keys == Keys::Never {
            if ui.ctx.input.pressed && self.open.as_ref().is_some_and(|open| open.stage == Stage::Choose) {
                self.close();
            }
            return Look::default();
        }
        let (now, is_known) = (Instant::now(), self.is_known());
        let step = self.open.as_mut().and_then(|open| open.stage.go_on((&self.ways, is_known), &desktop.windows, now));
        self.take(step, desktop);
        let Some(open) = &mut self.open else { return Look::default() };
        if let Some(due) = open.stage.due().filter(|due| *due > now) {
            ui.ctx.request_repaint_after(due - now);
        }
        let place = view::place(all, open.high, &open.stage, choices(&self.ways).len());
        let does = open.act(ui, place, &self.ways, desktop);
        match does {
            None => {}
            Some(Does::Stay) => self.close(),
            Some(Does::Leave(leave)) => self.choose(leave, desktop),
            Some(Does::Window(window)) => {
                let stage = self.open.as_ref().map(|open| &open.stage);
                let window = stage.map_or(window, |stage| stage.question(window, &desktop.windows));
                desktop.wish(window, Wish::Use);
                self.close();
            }
            Some(Does::Anyway) => {
                let step = self.open.as_mut().and_then(|open| open.stage.anyway(&desktop.windows, now));
                self.take(step, desktop);
            }
        }
        if does.is_some() {
            ui.ctx.request_repaint();
        }
        Look { input: None, blurred: area(place).rounded(CORNERS as i32) }
    }
}

impl Open {
    /// Draws the panel, and says what somebody has chosen on it.
    fn act(&mut self, ui: &mut Ui, place: Rect, ways: &Ways, desktop: &Desktop) -> Option<Does> {
        let is_mirrored = desktop.words.is_from_right();
        let all = view::all(&self.stage, ways, &desktop.windows);
        let columns = if self.stage == Stage::Choose { view::columns(place.width(), all.len()) } else { 1 };
        self.marked = self.marked.min(all.len().saturating_sub(1));
        let mut does = None;
        for key in ui.ctx.input.take_keys() {
            match key {
                Key::Escape => does = Some(Does::Stay),
                Key::Enter | Key::Space => does = all.get(self.marked).copied(),
                key => self.marked = go(self.marked, key, (all.len(), columns), is_mirrored),
            }
        }
        let is_outside = ui.ctx.input.pressed && ui.ctx.input.pointer.is_some_and(|pointer| !place.contains(pointer));
        if is_outside && self.stage == Stage::Choose {
            does = Some(Does::Stay);
        }
        edged(ui, place, CORNERS);
        let mut sheet = Sheet::new(ui, desktop, place);
        let clicked = sheet.show(&self.stage, &all, self.marked);
        let high = sheet.high();
        if (high - self.high).abs() > 0.5 {
            self.high = high;
            ui.ctx.request_relayout();
        }
        does.or(clicked)
    }
}

/// Something that lies over all screens, and has the keyboard on the `chosen` one.
pub fn over_all(name: &'static str, chosen: Option<ScreenId>, desktop: &Desktop) -> Vec<Layer> {
    let mut screens: Vec<ScreenId> = desktop.screens.iter().map(|screen| screen.id).collect();
    // The one with the panel may have been unplugged.
    let chosen = chosen.filter(|chosen| screens.contains(chosen)).or(screens.first().copied());
    if screens.is_empty() {
        screens.push(ScreenId::default());
    }
    let layer = |screen| Layer {
        name,
        screen,
        depth: Depth::Overlay,
        edges: Edges { top: true, bottom: true, left: true, right: true },
        size: (0, 0),
        // It also lies over the bars.
        keeps: -1,
        keys: if chosen.is_none_or(|chosen| chosen == screen) { Keys::Always } else { Keys::Never },
    };
    screens.into_iter().map(layer).collect()
}

/// Where the mark is after this key.
pub fn go(marked: usize, key: Key, (count, columns): (usize, usize), is_mirrored: bool) -> usize {
    let last = count.saturating_sub(1);
    let (on, back) = if is_mirrored { (Key::Left, Key::Right) } else { (Key::Right, Key::Left) };
    match key {
        Key::Tab => (marked + 1) % count.max(1),
        Key::Home => 0,
        Key::End => last,
        Key::Down => (marked + columns).min(last),
        Key::Up => marked.checked_sub(columns).unwrap_or(marked % columns.max(1)),
        key if key == on => (marked + 1).min(last),
        key if key == back => marked.saturating_sub(1),
        _ => marked,
    }
}

pub fn area(place: Rect) -> Area {
    let (x, y) = (place.min.x.round(), place.min.y.round());
    Area::new(x as i32, y as i32, (place.max.x.round() - x) as i32, (place.max.y.round() - y) as i32)
}

#[cfg(test)]
mod tests {
    use alovira::input::Key;

    use super::go;

    #[test]
    fn the_arrows_go_as_people_read() {
        let row = |marked, key, is_mirrored| go(marked, key, (4, 4), is_mirrored);
        assert_eq!([row(0, Key::Right, false), row(3, Key::Right, false), row(0, Key::Left, false)], [1, 3, 0]);
        assert_eq!([row(0, Key::Left, true), row(1, Key::Right, true)], [1, 0]);
        // Two rows: three, and two below them.
        let grid = |marked, key| go(marked, key, (5, 3), false);
        assert_eq!([grid(1, Key::Down), grid(2, Key::Down), grid(4, Key::Up), grid(1, Key::Up)], [4, 4, 1, 1]);
        assert_eq!([grid(4, Key::Tab), grid(2, Key::Home), grid(2, Key::End)], [0, 0, 4]);
        assert_eq!(go(0, Key::Tab, (0, 1), false), 0);
    }
}
