//! Shows for a moment how loud the sound or how bright the screen or the keys are, after a key for it.

use super::*;
use crate::power::{Step, step_light};
use std::time::Instant;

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
    let percent = |text: &str| text.parse::<u32>().ok().filter(|percent| *percent <= 100);
    let key = words.first()?.as_str();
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
    match (key, &words[1..]) {
        ("volume", [value]) => call(&["wpctl", "set-volume", SINK, &format!("{}%", percent(value)?)]),
        ("brightness", [value]) => {
            call(&["brightnessctl", "--quiet", "--min-value=1", "set", &format!("{}%", percent(value)?)]);
        }
        ("louder", []) => call(&["wpctl", "set-volume", "-l", "1", SINK, "5%+"]),
        ("quieter", []) => call(&["wpctl", "set-volume", SINK, "5%-"]),
        ("mute", []) => call(&["wpctl", "set-mute", SINK, "toggle"]),
        ("brighter", []) => call(&["brightnessctl", "--quiet", "set", "10%+"]),
        ("darker", []) => call(&["brightnessctl", "--quiet", "--min-value=1", "set", "10%-"]),
        _ => return None,
    }
    let light = matches!(key, "brighter" | "darker" | "brightness");
    let (value, muted) = if light { (brightness()?, false) } else { sound()? };
    if !light {
        run(&["undora", "sound", "audio-volume-change"]);
    }
    let kind = if light { "light" } else { "sound" };
    Some(vec!["level".to_string(), kind.to_string(), format!("{value:.2}"), muted.to_string()])
}

impl Shell {
    pub fn show_level(&mut self, kind: &str, value: &str, muted: &str) {
        let Ok(value) = value.parse::<f32>() else { return };
        let (value, muted) = (value.clamp(0.0, 1.0), muted == "true");
        let what = match kind {
            "light" => What::Light,
            "keys" => What::Keys,
            _ => What::Sound,
        };
        match what {
            What::Light => self.brightness = Some(value),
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
            Level { muted, value, .. } if *muted || *value == 0.0 => icons::SPEAKER_MUTE,
            _ => icons::SPEAKER,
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
            self.label(ui, self.turn(area, place), name, bold, color);
            let place = rect(area.max.x - width, area.min.y, width, area.height());
            let ink = if *on { accent } else { ui.surface.secondary() };
            self.label(ui, self.turn(area, place), state, bold, ink);
            return ui.ctx.request_repaint_after(TIME.saturating_sub(level.since.elapsed()));
        }
        let line = rect(area.min.x + 38.0, area.center().y - 3.0, area.width() - 84.0, 6.0);
        let ground = ui.surface.fill();
        ui.painter().fill(self.turn(area, line), Corners::Capsule, ground);
        let value = ui.ctx.animate(Id::new("level"), level.value, Motion::SMOOTH);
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
