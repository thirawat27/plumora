//! Shows for a moment how loud the sound or how bright the screen or the keys are, after a key for it.

use super::*;
use crate::power::{Step, step_light};
use crate::system::{self, Hands, Pointers, pipes, pipes::LOUDEST};
use std::time::Instant;

/// What one press of a key changes.
const STEP: f32 = 0.05;

/// How long it stays after the last key.
const TIME: Duration = Duration::from_millis(1600);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum What {
    Sound,
    Light,
    Keys,
}

pub struct Level {
    what: What,
    value: f32,
    muted: bool,
    /// Something that is on or off now, in place of all that: its drawing and its name.
    sign: Option<(Icon, String, bool)>,
    since: Instant,
}

/// Does what a key means and says what the desktop shall show. This happens in the program that
/// the key has started: the keys work even if no desktop runs.
pub fn change(words: &[String]) -> Option<Vec<String>> {
    let call = |words: &[&str]| {
        let result = std::process::Command::new(words[0]).args(&words[1..]).status();
        if let Err(error) = result {
            eprintln!("{}: {error}", words[0]);
        }
    };
    const SINK: &str = "@DEFAULT_AUDIO_SINK@";
    let percent = |text: &str, most: u32| text.parse::<u32>().ok().filter(|percent| *percent <= most);
    let most = || if Style::read().louder { LOUDEST } else { 1.0 };
    let key = words.first()?.as_str();
    if key == "touchpad" {
        return touchpad(&words[1..]);
    }
    let step = match key {
        "keys-brighter" => Some(Step::More),
        "keys-darker" => Some(Step::Less),
        "keys-light" => Some(Step::Turn),
        _ => None,
    };
    if let Some(step) = step.filter(|_| words.len() == 1) {
        // Without such a light there is nothing to show.
        let value = step_light(step).map_or(String::new(), |light| format!("{:.2}", light.part()));
        return Some(["level", "keys", &value, "false"].map(str::to_string).to_vec());
    }
    let mut changed = None;
    match (key, &words[1..]) {
        ("volume", [value]) => {
            let new = percent(value, (LOUDEST * 100.0) as u32)? as f32 / 100.0;
            changed = change_sound(|_| new.min(most()));
        }
        ("brightness", [value]) => {
            call(&[
                "brightnessctl",
                "--quiet",
                "--min-value=1",
                "set",
                &format!("{}%", percent(value, 100)?),
            ]);
        }
        ("louder", []) => changed = change_sound(|now| (now + STEP).min(most())),
        ("quieter", []) => changed = change_sound(|now| (now - STEP).max(0.0)),
        ("mute", []) => call(&["wpctl", "set-mute", SINK, "toggle"]),
        ("brighter", []) => call(&["brightnessctl", "--quiet", "set", "10%+"]),
        ("darker", []) => call(&["brightnessctl", "--quiet", "--min-value=1", "set", "10%-"]),
        _ => return None,
    }
    let light = matches!(key, "brighter" | "darker" | "brightness");
    let (value, muted) = if light { (brightness()?, false) } else { changed.or_else(system::playing)? };
    if !light {
        run(&["undora", "sound", "audio-volume-change"]);
    }
    let kind = if light { "light" } else { "sound" };
    Some(vec!["level".to_string(), kind.to_string(), format!("{value:.2}"), muted.to_string()])
}

/// Makes everything louder or quieter, and says how loud it is now, and whether it is silent all the same.
fn change_sound(new: impl Fn(f32) -> f32) -> Option<(f32, bool)> {
    let sounds = pipes::Table::read().map(|table| table.sounds());
    if let Some(way) = sounds.and_then(|sounds| sounds.outputs.into_iter().find(|way| way.chosen)) {
        let new = new(way.volume());
        way.set_volumes(&pipes::as_loud(&way.volumes, new));
        return Some((new, way.muted));
    }
    // `wpctl` is there without the other tools of PipeWire, but it forgets the balance.
    let (volume, muted) = system::playing()?;
    let new = new(volume);
    let words = ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{new:.2}")];
    crate::apps::call(&words).then_some((new, muted))
}

/// The key beside a touchpad, which turns it off and on. Without a touchpad it does nothing.
fn touchpad(words: &[String]) -> Option<Vec<String>> {
    let mut hands = Hands::read();
    hands.pad = match words {
        [] => !hands.pad,
        [word] if word == "on" => true,
        [word] if word == "off" => false,
        _ => return None,
    };
    if !Pointers::read().touchpad {
        return Some(Vec::new());
    }
    hands.set();
    let value = if hands.pad { "1" } else { "0" };
    Some(["level", "touchpad", value, "false"].map(str::to_string).to_vec())
}

impl Shell {
    pub fn show_level(&mut self, kind: &str, value: &str, muted: &str) {
        let Some(value) = value.parse().ok().filter(|value: &f32| value.is_finite()) else { return };
        if kind == "touchpad" {
            return self.touchpad_is(value > 0.0);
        }
        let (mut value, muted) =
            (value.clamp(0.0, if kind == "sound" { LOUDEST } else { 1.0 }), muted == "true");
        let what = match kind {
            "light" => What::Light,
            "keys" => What::Keys,
            _ => What::Sound,
        };
        match what {
            What::Light => {
                self.see_light(Some(value));
                value = self.brightness.unwrap_or(value);
            }
            // UPower tells it.
            What::Keys => {}
            What::Sound => (self.volume, self.muted) = (value, muted),
        }
        self.level = Some(Level { what, value, muted, sign: None, since: Instant::now() });
    }

    pub(super) fn show_on_or_off(&mut self, icon: Icon, name: String, on: bool) {
        let sign = Some((icon, name, on));
        self.level = Some(Level { what: What::Sound, value: 0.0, muted: false, sign, since: Instant::now() });
    }

    pub fn forget_level(&mut self) {
        self.level.take_if(|level| level.since.elapsed() >= TIME);
    }

    pub(super) fn level(&mut self, ui: &mut Ui) {
        let Some(level) = &self.level else { return };
        let area = ui.area();
        let (color, accent) = (ui.surface.text(), ui.ctx.theme.accent);
        let icon = match level {
            Level { sign: Some((icon, ..)), .. } => *icon,
            Level { what: What::Light, .. } => icons::SUN,
            Level { what: What::Keys, .. } => icons::KEYBOARD,
            Level { muted, value, .. } => Self::sound_sign(*value, *muted, false),
        };
        let name = match level {
            Level { sign: Some((_, name, _)), .. } => name,
            Level { what: What::Light, .. } => self.say(Word::Brightness),
            Level { what: What::Keys, .. } => self.say(Word::KeyLight),
            _ => self.say(Word::Volume),
        };
        let state = match level {
            Level { sign: Some((.., on)), .. } => {
                self.say(if *on { Word::On } else { Word::Off }).to_string()
            }
            _ if level.muted => self.say(Word::Off).to_string(),
            _ => format!("{:.0}%", level.value * 100.0),
        };
        announce(ui, &format!("{name}: {state}"));
        let sign = self.turn(area, rect(area.min.x, area.min.y, 24.0, area.height()));
        ui.painter().icon(sign.center(), 20.0, icon, color);
        if let Some((_, name, on)) = &level.sign {
            let bold = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
            let state = self.say(if *on { Word::On } else { Word::Off });
            let width = width_of(ui, state, &bold, area.width() / 3.0) + 1.0;
            let place = rect(area.min.x + 38.0, area.min.y, area.width() - 50.0 - width, area.height());
            // A long name goes on in a second line.
            let is_long = width_of(ui, name, &bold, f32::MAX) > place.width();
            let two_lines = TextStyle::new(13.0).weight(Weight::Bold).max_lines(2);
            let style = if is_long { two_lines } else { bold };
            self.write(ui, self.turn(area, place), name, style, color);
            let place = rect(area.max.x - width, area.min.y, width, area.height());
            let ink = if *on { accent } else { ui.surface.secondary() };
            self.label(ui, self.turn(area, place), state, bold, ink);
            return ui.ctx.request_repaint_after(TIME.saturating_sub(level.since.elapsed()));
        }
        let line = rect(area.min.x + 38.0, area.center().y - 3.0, area.width() - 84.0, 6.0);
        let ground = ui.surface.fill();
        ui.painter().fill(self.turn(area, line), Corners::Capsule, ground);
        // The line has room for more than everything, if there can be more.
        let most = if level.what != What::Sound { 1.0 } else { self.loudest().max(level.value) };
        if most > 1.0 {
            let mark = rect(line.min.x + line.width() / most - 1.0, line.min.y - 4.0, 2.0, 14.0);
            let quiet = ui.surface.secondary();
            ui.painter().fill(self.turn(area, mark), 1.0, quiet);
        }
        let value = ui.ctx.animate(Id::new("level"), level.value / most, Motion::SMOOTH);
        let full = rect(line.min.x, line.min.y, (line.width() * value).max(6.0), 6.0);
        let ink = if level.muted { ui.surface.secondary() } else { accent };
        ui.painter().fill(self.turn(area, full), Corners::Capsule, ink);
        let text = self.turn(area, rect(area.max.x - 40.0, area.min.y, 40.0, area.height()));
        let percent = format!("{:.0}%", level.value * 100.0);
        let side = if self.language.starts_right() { 0.0 } else { 1.0 };
        write(ui, text, &percent, TextStyle::new(13.0).max_lines(1), color, side);
        ui.ctx.request_repaint_after(TIME.saturating_sub(level.since.elapsed()));
    }
}
