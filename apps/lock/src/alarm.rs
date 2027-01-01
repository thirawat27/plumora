//! An alarm that rings while the screens are locked. Whoever is woken by it stops it without the password.

use alovira::text::TextAlign;
use alovira::{Color, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::link::{AlarmAct, Ringing};
use plumora_look::settings::LockNotices;
use plumora_look::words::to_say;
use plumora_look::{Desktop, button, hours, layout, panel, told, told_heading};

const WIDE: f32 = 340.0;
const HIGH: f32 = 116.0;
const PAD: f32 = 14.0;
const BUTTON: f32 = 38.0;
const TITLE: TextStyle = TextStyle::new(16.0).weight(Weight::Semibold).align(TextAlign::Center).max_lines(1);
const WORD: TextStyle = TextStyle::new(14.0).weight(Weight::Medium).align(TextAlign::Center).max_lines(1);

/// What everybody may read of it.
pub fn title(desktop: &Desktop, ringing: &Ringing, how: LockNotices) -> String {
    let (words, time) = (&desktop.words, jiff::civil::time(ringing.hour, ringing.minute, 0, 0));
    let time = words.fill("Alarm at {time}", &[("time", &words.time(time, hours(&desktop.settings, words), false))]);
    if how == LockNotices::All && !ringing.name.is_empty() { format!("{} · {time}", ringing.name) } else { time }
}

/// How much room it takes above what somebody types.
pub const ROOM: f32 = HIGH + PAD;

/// Draws it in the middle of the top of this room.
pub fn show(ui: &mut Ui, desktop: &Desktop, room: Rect, title: &str) -> Option<AlarmAct> {
    let wide = WIDE.min(room.width() - 24.0);
    let place = rect((room.center().x - 0.5 * wide).round(), room.min.y + PAD, wide, HIGH);
    panel(ui, place, 16.0);
    let title = layout(ui, title, &TITLE, Some(wide - 2.0 * PAD));
    let (ink, accent) = (ui.surface.text(), ui.ctx.theme.accent);
    told_heading(ui, "alarm", place, title.text());
    ui.painter().text(vec2(place.min.x + PAD, place.min.y + PAD + 4.0), &title, ink);
    let own = 0.5 * (wide - 3.0 * PAD);
    let top = place.max.y - PAD - BUTTON;
    let (one, other) = (rect(place.min.x + PAD, top, own, BUTTON), rect(place.max.x - PAD - own, top, own, BUTTON));
    let (later, stop) = if desktop.words.is_from_right() { (other, one) } else { (one, other) };
    let mut does = None;
    let all = [("later", later, to_say("Later"), AlarmAct::Later), ("stop", stop, to_say("Stop"), AlarmAct::Stop)];
    for (name, place, text, act) in all {
        let (ground, ink) = if act == AlarmAct::Stop { (accent, Color::WHITE) } else { (ui.surface.fill(), ink) };
        ui.painter().fill(place, 12.0, ground);
        let response = button(ui, name, place, false);
        told(ui, &response, place, desktop.words.say(text));
        if response.clicked {
            does = Some(act);
        }
        let text = layout(ui, desktop.words.say(text), &WORD, Some(place.width()));
        ui.painter().text(vec2(place.min.x, (place.center().y - 0.5 * text.size.y).round()), &text, ink);
    }
    does
}
