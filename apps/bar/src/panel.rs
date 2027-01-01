//! The control panel: what somebody wants to change quickly, the calendar, and the notices that are kept. It knows more
//! than the bars only as long as it is open.

mod day;
mod energy;
mod form;
mod here;
mod kept;
mod levels;
mod month;
mod music;
mod plans;
mod tiles;

use std::time::{Duration, Instant};

use alovira::input::Key;
use alovira::{Rect, Scroll, Ui, vec2};
use plumora_look::corner::{free, place, room};
use plumora_look::link::{Bluetooth, Light, Music, Notice, NoticeStand, State, Topic};
use plumora_look::settings::{Bar, Part};
use plumora_look::surface::{Depth, Edges, Keys, Layer, Look, ScreenId};
use plumora_look::{Desktop, follow_arrows, panel};

use crate::answers::Reply;
use crate::card::WIDTH;
use crate::rail::{CORNERS, area};
use crate::status::Status;
use here::{BAR, Here};
use kept::Kept;
use levels::Levels;
use music::Seeks;
use plans::Plans;
use tiles::{Fingers, Known};

pub const NAME: &str = "plumora-panel";
/// What has to be known only for the panel.
pub const TOPICS: [Topic; 6] =
    [Topic::Bluetooth, Topic::Screen, Topic::Notices, Topic::NoticeStand, Topic::Music, Topic::Days];
/// The daemon tells all of it at once. It is not waited for longer than this.
const WAIT: Duration = Duration::from_millis(150);
/// It says how old the notices are.
const AGAIN: Duration = Duration::from_secs(30);

const PAD: f32 = 14.0;
/// Between two cards.
const GAP: f32 = 8.0;
/// Of the column with what can be changed. The notices have the other one.
const WIDE: f32 = 336.0;
/// As much of the notices is always seen when there are any.
const LEAST: f32 = 120.0;
/// So high it is at most with the calendar below what can be changed.
const LOW: f32 = 640.0;
/// The panel does not become higher only for more of them.
const MOST: f32 = 236.0;

pub struct Panel {
    /// The name of its screen. Empty where nobody knows it: then the window manager takes the one that is used.
    pub screen: String,
    began: Instant,
    bluetooth: Option<Bluetooth>,
    light: Option<Option<Light>>,
    notices: Option<Vec<Notice>>,
    stand: Option<NoticeStand>,
    music: Option<Option<Music>>,
    levels: Levels,
    plans: Plans,
    seeks: Seeks,
    reply: Option<Reply>,
    fingers: Fingers,
}

impl Panel {
    pub fn new(screen: String) -> Self {
        Self {
            screen,
            began: Instant::now(),
            bluetooth: None,
            light: None,
            notices: None,
            stand: None,
            music: None,
            levels: Levels::default(),
            plans: Plans::default(),
            seeks: Seeks::default(),
            reply: None,
            fingers: Fingers::read(),
        }
    }

    pub fn layer(&self, desktop: &Desktop) -> Layer {
        let screen = desktop.screens.iter().find(|screen| screen.name == self.screen);
        Layer {
            name: NAME,
            screen: screen.map_or_else(ScreenId::default, |screen| screen.id),
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            keeps: 0,
            keys: Keys::Always,
        }
    }

    pub fn hear(&mut self, state: &State) {
        match state {
            State::Bluetooth(bluetooth) => self.bluetooth = Some(bluetooth.clone()),
            State::Screen(light) => self.light = Some(*light),
            State::NoticeStand(stand) => self.stand = Some(stand.clone()),
            State::Days(days) => self.plans.hear(days),
            State::Music(music) => self.music = Some(music.clone()),
            State::Notices(notices) => {
                let has_reply = |number| notices.iter().any(|it: &Notice| it.number == number && it.reply.is_some());
                self.reply = self.reply.take().filter(|reply| has_reply(reply.number));
                self.notices = Some(notices.clone());
            }
            _ => {}
        }
    }

    /// What the daemon does for it alone ends.
    pub fn close(self, desktop: &mut Desktop) {
        desktop.act(plans::end());
    }

    /// How long until it can be drawn without something that jumps in a moment later.
    fn waits(&self) -> Option<Duration> {
        let is_known = self.bluetooth.is_some() && self.light.is_some() && self.stand.is_some();
        let is_known = is_known && self.music.is_some() && self.notices.is_some();
        WAIT.checked_sub(self.began.elapsed()).filter(|_| !is_known)
    }

    /// The bars are those of its screen. Says whether it closes now.
    pub fn draw(&mut self, ui: &mut Ui, desktop: &mut Desktop, bars: &[Bar], status: &mut Status) -> (Look, bool) {
        let free = free(ui.area(), bars);
        // A click on a bar belongs to the bar, which then closes the panel.
        let input = Some(vec![area(free)]);
        if let Some(wait) = self.waits() {
            ui.ctx.request_repaint_after(wait.max(Duration::from_millis(1)));
            return (Look { input, blurred: Vec::new() }, false);
        }
        ui.ctx.request_repaint_after(AGAIN);
        if self.reply.is_none() && !self.plans.is_written() {
            follow_arrows(ui);
        }
        let notices = self.notices.take().unwrap_or_default();
        let kept = Kept::new(ui, &notices, self.reply.as_ref(), desktop);
        // Somebody else shows them, and then there are none here.
        let has_kept = !notices.is_empty() || self.stand.as_ref().is_none_or(|stand| stand.is_ours);
        let kept = has_kept.then_some(kept);
        let mut here = Here { is_mirrored: desktop.words.is_from_right(), desktop, is_done: false };
        let whole = self.show(ui, &mut here, (free, bars), status, kept);
        let is_done = here.is_done;
        self.notices = Some(notices);
        self.plans.follow_keys(ui);
        let input_now = &mut ui.ctx.input;
        let is_outside = (input_now.pressed || input_now.secondary_clicked)
            && input_now.pointer.is_some_and(|pointer| !whole.contains(pointer));
        let is_left = input_now.take_key(Key::Escape);
        (Look { input, blurred: area(whole).rounded(CORNERS as i32) }, is_done || is_outside || is_left)
    }

    /// Says where it is.
    fn show(
        &mut self,
        ui: &mut Ui,
        here: &mut Here,
        (free, bars): (Rect, &[Bar]),
        status: &mut Status,
        kept: Option<Kept<'_>>,
    ) -> Rect {
        let is_wide = room(free).width() >= 3.0 * PAD + WIDE + WIDTH;
        let controls: f32 = self.parts(here, status).iter().map(|(_, high)| high + GAP).sum::<f32>() - GAP;
        // Where there is little to change, the calendar has its place below it.
        let month = month::high(here);
        let is_low = controls + GAP + month + 2.0 * PAD <= LOW.min(room(free).height()) && kept.is_some();
        let list = kept.as_ref().map_or(0.0, |kept| kept::HEAD + kept.high() + GAP);
        let (wide, high) = if is_wide {
            // Many of them would only leave an empty place below what can be changed.
            let list = list.min(kept::HEAD + MOST + GAP);
            let high = if is_low { controls + GAP + month } else { controls.max(month + list) };
            (3.0 * PAD + WIDE + WIDTH, high)
        } else {
            (2.0 * PAD + WIDTH, controls + GAP + month + list)
        };
        let size = (wide, (high + 2.0 * PAD).ceil());
        let whole = place(free, bars, here.is_mirrored, size, (&[Part::Clock, Part::Status], 2));
        panel(ui, whole, CORNERS);
        if !is_wide {
            scrolled(ui, "all", here.place(whole, PAD, 0.0, whole.width() - 2.0 * PAD, whole.height()), |ui| {
                self.show_controls(ui, here, status);
                self.show_rest(ui, here, kept);
            });
            return whole;
        }
        scrolled(ui, "controls", here.place(whole, PAD, 0.0, WIDE, whole.height()), |ui| {
            self.show_controls(ui, here, status);
            if is_low {
                self.show_rest(ui, here, None);
            }
        });
        // What can be changed is at one side, and what has happened at the other.
        let line = here.place(whole, 1.5 * PAD + WIDE, PAD, 1.0, whole.height() - 2.0 * PAD);
        let color = ui.surface.separator();
        ui.painter().fill(line, 0.0, color);
        let column = here.place(whole, 2.0 * PAD + WIDE, 0.0, WIDTH, whole.height());
        let rest = column.height() - 2.0 * PAD - kept::HEAD;
        let beside = rest - GAP - month;
        match kept {
            Some(kept) if is_low => {
                kept.show_head(ui, here, here.place(column, 0.0, PAD, WIDTH, kept::HEAD));
                let list = here.place(column, 0.0, PAD + kept::HEAD, WIDTH, rest);
                kept.show_scrolled(ui, here, list, &mut self.reply);
            }
            // The calendar stays beside the clock, and the list above it scrolls alone.
            Some(kept) if beside >= kept.high().min(LEAST) => {
                kept.show_head(ui, here, here.place(column, 0.0, PAD, WIDTH, kept::HEAD));
                let list = here.place(column, 0.0, PAD + kept::HEAD, WIDTH, beside);
                kept.show_scrolled(ui, here, list, &mut self.reply);
                let plans = here.place(column, 0.0, whole.height() - PAD - month, WIDTH, month);
                self.plans.show(ui, here, plans);
            }
            kept => scrolled(ui, "rest", column, |ui| self.show_rest(ui, here, kept)),
        }
        whole
    }

    /// What this computer has, and how high each of it is.
    fn parts(&self, here: &Here, status: &Status) -> Vec<(Control, f32)> {
        let (light, music) = (self.light.flatten(), self.music.as_ref().and_then(Option::as_ref));
        let known = Known {
            network: &status.network,
            bluetooth: self.bluetooth.as_ref(),
            stand: self.stand.as_ref(),
            airplane: status.airplane,
            fingers: self.fingers,
        };
        let all = [
            (Control::Tiles, known.high(here)),
            (Control::Levels, self.levels.high(status, light)),
            (Control::Energy, energy::high(&status.power)),
            (Control::Music, music.map_or(0.0, music::high)),
        ];
        all.into_iter().filter(|(_, high)| *high > 0.0).collect()
    }

    fn show_controls(&mut self, ui: &mut Ui, here: &mut Here, status: &mut Status) {
        for (part, high) in self.parts(here, status) {
            let area = ui.allocate(vec2(ui.available_width(), high));
            ui.space(GAP);
            match part {
                Control::Tiles => {
                    let (bluetooth, stand) = (self.bluetooth.as_ref(), self.stand.as_ref());
                    let (airplane, fingers) = (status.airplane, self.fingers);
                    Known { network: &status.network, bluetooth, stand, airplane, fingers }.show(ui, here, area);
                }
                Control::Levels => {
                    let mut light = self.light.flatten();
                    self.levels.show(ui, here, area, status, &mut light);
                    self.light = Some(light);
                }
                Control::Energy => energy::show(ui, here, area, &mut status.power),
                Control::Music => {
                    if let Some(Some(music)) = &self.music {
                        music::show(ui, here, area, music, &mut self.seeks);
                    }
                }
            }
        }
    }

    /// The calendar, and below it the notices.
    fn show_rest(&mut self, ui: &mut Ui, here: &mut Here, kept: Option<Kept<'_>>) {
        let area = ui.allocate(vec2(ui.available_width(), month::high(here)));
        self.plans.show(ui, here, area);
        ui.space(GAP);
        if let Some(kept) = kept {
            let head = ui.allocate(vec2(ui.available_width(), kept::HEAD));
            kept.show_head(ui, here, head);
            let area = ui.allocate(vec2(ui.available_width(), kept.high()));
            kept.show(ui, here, area, &mut self.reply);
            ui.space(GAP);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Control {
    Tiles,
    Levels,
    Energy,
    Music,
}

/// All of a column from the upper to the lower edge of the panel, under which it goes away.
fn scrolled(ui: &mut Ui, name: &str, column: Rect, show: impl FnOnce(&mut Ui)) {
    let id = ui.name(name);
    let around = Rect::from_center_size(column.center(), column.size() + vec2(2.0 * BAR, 0.0));
    ui.at(id, around, |ui| {
        let area = Scroll::vertical().id(name).height(column.height()).content_width(column.width());
        // The last gap is part of what is below. The corners are round.
        area.bar_inset(1.0).insets(PAD, PAD - GAP).show(ui, |ui| {
            ui.spacing = 0.0;
            show(ui);
        });
    });
}

#[cfg(test)]
mod tests;
