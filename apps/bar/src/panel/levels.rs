//! How loud it is and on what it plays, and how bright the screen is.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Rect, TextStyle, Ui, icons};
use plumora_look::link::{Act, Level, Light, SoundAct, Source};
use plumora_look::words::to_say;
use plumora_look::{button, ground};

use super::here::{Here, NAME, PAD, ROW, SMALL};
use crate::status::{Status, sound_sign};

const DEVICE: f32 = 36.0;
const AMOUNT: f32 = 46.0;
/// Above the first row, and below the last one.
const SPACE: f32 = 4.0;
const PERCENT: TextStyle = TextStyle::new(13.0).max_lines(1);

#[derive(Default)]
pub struct Levels {
    /// The devices on which it could play are listed.
    is_open: bool,
}

impl Levels {
    /// Nothing for a computer that has neither.
    pub fn high(&self, status: &Status, light: Option<Light>) -> f32 {
        let outputs = status.sound.outputs.len();
        let mut high = 0.0;
        if outputs > 0 {
            high += ROW + DEVICE * (1 + if self.is_open && outputs > 1 { outputs } else { 0 }) as f32;
        }
        high += if light.is_some() { ROW } else { 0.0 };
        if high > 0.0 { high + 2.0 * SPACE } else { 0.0 }
    }

    pub fn show(&mut self, ui: &mut Ui, here: &mut Here, area: Rect, status: &mut Status, light: &mut Option<Light>) {
        ground(ui, area);
        let mut top = SPACE;
        if !status.sound.outputs.is_empty() {
            self.show_sound(ui, here, here.place(area, 0.0, top, area.width(), ROW), status);
            top += ROW;
            top += self.show_devices(ui, here, here.place(area, 0.0, top, area.width(), DEVICE), status);
        }
        if let Some(light) = light {
            let row = here.place(area, 0.0, top, area.width(), ROW);
            let (name, ink) = (here.say("Brightness"), ui.surface.text());
            let sign = here.place(row, PAD - 4.0, 4.0, SMALL, SMALL);
            ui.painter().icon(sign.center(), 18.0, icons::SUN, ink);
            let percent = |light: &Light| (100 * light.now + light.most / 2) / light.most.max(1);
            if let Some(to) = level(ui, here, row, &name, percent(light)) {
                // Nobody wants to look for the slider in the dark.
                light.now = (light.most * to.max(1)).div_ceil(100);
                here.act(Act::Screen(light.now));
            }
        }
    }

    fn show_sound(&self, ui: &mut Ui, here: &mut Here, row: Rect, status: &mut Status) {
        let Some(output) = status.output() else { return };
        let (source, level_now, icon) = (Source::Output(output.id.clone()), output.level, sound_sign(output));
        let tip =
            here.say(if level_now.is_silent { to_say("Turn the sound on") } else { to_say("Turn the sound off") });
        let sign = here.place(row, PAD - 4.0, 4.0, SMALL, SMALL);
        let mut set = |here: &mut Here, does: SoundAct, change: &dyn Fn(&mut Level)| {
            // Until the daemon has told it, or the slider would jump back.
            let id = if let Source::Output(id) = &source { id } else { return };
            let own = status.sound.outputs.iter_mut().find(|output| output.id == *id);
            own.into_iter().for_each(|output| change(&mut output.level));
            here.act(Act::Sound(does));
        };
        if here.sign(ui, sign, icon, &tip) {
            let is_silent = !level_now.is_silent;
            set(here, SoundAct::Silent(source.clone(), is_silent), &|level| level.is_silent = is_silent);
        }
        let name = here.say("Volume");
        if let Some(to) = level(ui, here, row, &name, level_now.loud.into()) {
            let loud = to as u16;
            if level_now.is_silent && loud > 0 {
                set(here, SoundAct::Silent(source.clone(), false), &|level| level.is_silent = false);
            }
            set(here, SoundAct::Loud(source.clone(), loud), &|level| level.loud = loud);
        }
    }

    /// Says how high it is.
    fn show_devices(&mut self, ui: &mut Ui, here: &mut Here, row: Rect, status: &mut Status) -> f32 {
        let outputs = &status.sound.outputs;
        let Some(own) = status.output() else { return 0.0 };
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        let wide = row.width() - 2.0 * PAD - SMALL;
        let place = here.place(row, PAD - 4.0, 1.0, wide + 4.0, DEVICE - 2.0);
        let text = here.place(row, PAD + 6.0, 0.0, wide - 36.0, DEVICE);
        if outputs.len() > 1 {
            let response = button(ui, "devices", place, false);
            let name = here.say("Play on");
            ui.describe(|| AccessNode::new(response.id, Role::Button, place, &name).value(own.name.clone()));
            let icon = if self.is_open { icons::CHEVRON_UP } else { icons::CHEVRON_DOWN };
            let end = here.place(place, place.width() - 26.0, 0.0, 18.0, place.height());
            ui.painter().icon(end.center(), 15.0, icon, quiet);
            if response.clicked {
                self.is_open = !self.is_open;
                ui.ctx.request_repaint();
            }
        } else {
            self.is_open = false;
        }
        here.text(ui, text, &own.name, &NAME, ink);
        here.more(ui, here.place(row, row.width() - PAD - SMALL + 6.0, 1.0, SMALL - 4.0, DEVICE - 2.0), "sound");
        if !self.is_open {
            return DEVICE;
        }
        let mut chosen = None;
        for (at, output) in outputs.iter().enumerate() {
            let row = here.place(row, 0.0, DEVICE * (at + 1) as f32, row.width(), DEVICE);
            let place = here.place(row, PAD - 4.0, 1.0, row.width() - 2.0 * PAD + 8.0, DEVICE - 2.0);
            let response = button(ui, ("device", &output.id), place, false);
            ui.describe(|| AccessNode::new(response.id, Role::Radio, place, &output.name).toggled(output.id == own.id));
            if output.id == own.id {
                let accent = ui.ctx.theme.accent;
                ui.painter().icon(
                    here.place(place, 6.0, 0.0, 18.0, place.height()).center(),
                    16.0,
                    Icon::Check,
                    accent,
                );
            }
            let text = here.place(place, 32.0, 0.0, place.width() - 40.0, place.height());
            here.text(ui, text, &output.name, &NAME, ink);
            if response.clicked {
                chosen = Some(output.id.clone());
            }
        }
        let high = DEVICE * (outputs.len() + 1) as f32;
        if let Some(id) = chosen {
            status.sound.outputs.iter_mut().for_each(|output| output.is_chosen = output.id == id);
            here.act(Act::Sound(SoundAct::Choose(Source::Output(id))));
        }
        high
    }
}

/// The slider of a row with what it says, in percent. Says to what it was moved.
fn level(ui: &mut Ui, here: &Here, row: Rect, name: &str, now: u32) -> Option<u32> {
    let from = PAD + SMALL + 4.0;
    let place = here.place(row, from, 5.0, row.width() - from - AMOUNT - PAD, 32.0);
    let (to, is_new, _) = here.slider(ui, place, name, now, 100);
    let quiet = ui.surface.secondary();
    let end = here.place(row, row.width() - AMOUNT - PAD + 4.0, 0.0, AMOUNT, ROW);
    here.text_in(ui, end, &format!("{}%", if is_new { to } else { now }), &PERCENT, quiet);
    is_new.then_some(to)
}
