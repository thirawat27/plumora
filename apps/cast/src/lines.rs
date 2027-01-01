//! What can be turned on and off below the pictures, and the details of a video.

use alovira::{Icon, Rect, TextStyle, Toggle, Ui, Vec2, icons, rect, vec2};
use plumora_look::link::Uses;
use plumora_look::settings::{
    Choice, Kind, Number, Setting, VIDEO_AFTER, VIDEO_FILES, VIDEO_QUALITY, VIDEO_RATE, VIDEO_SIZE,
};
use plumora_look::words::{Words, to_say};
use plumora_look::{RULED_HIGH, arrow, button, layout_line, one_of, ruled, told};

use crate::chosen::Chosen;
use crate::details::Details;

/// How high a line is, and on a low screen.
const LINE: [f32; 2] = [46.0, 40.0];
/// The same for one with numbers below its slider.
const RULED: [f32; 2] = [RULED_HIGH + 8.0, RULED_HIGH + 2.0];
/// A switch, and buttons beside each other.
const SWITCH: Vec2 = Vec2 { x: 52.0, y: 28.0 };
const BUTTONS: f32 = 38.0;
const TEXT: TextStyle = TextStyle::new(14.0).max_lines(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Uses,
    Clipboard,
    Remembers,
    Sound,
    Microphone,
    Pointer,
    Rate,
    Quality,
    Size,
    Files,
    After,
    /// The next videos are like this one.
    Keeps,
    /// Shows the details of a video, or the pictures again.
    More,
}

impl Line {
    pub fn high(self, is_low: bool) -> f32 {
        let is_ruled = matches!(self, Self::Rate | Self::Quality | Self::Size | Self::After);
        (if is_ruled { RULED } else { LINE })[usize::from(is_low)]
    }
}

fn about(line: Line, has_more: bool) -> (Icon, &'static str) {
    match line {
        Line::Uses => (icons::MOUSE, to_say("It can use the mouse and the keyboard")),
        Line::Clipboard => (icons::CLIPBOARD, to_say("It can use what is copied")),
        Line::Remembers => (icons::CHECK, to_say("Allow it the next time without asking")),
        Line::Sound => (icons::SPEAKER, to_say("With what the computer plays")),
        Line::Microphone => (icons::MICROPHONE, to_say("With the microphone")),
        Line::Pointer => (icons::MOUSE, to_say("With the pointer")),
        Line::Rate => (icons::VIDEO, to_say("Frames in a second")),
        Line::Quality => (icons::SPARKLES, to_say("Quality")),
        Line::Size => (icons::EXPAND, to_say("Size")),
        Line::Files => (icons::FILM, to_say("Kind of the file")),
        Line::After => (icons::TIMER, to_say("Countdown")),
        Line::Keeps => (icons::CHECK, to_say("Use these the next time, too")),
        Line::More if has_more => (icons::SLIDERS, to_say("Back to the pictures")),
        Line::More => (icons::SLIDERS, to_say("Adjust it yourself")),
    }
}

/// Says whether somebody wants to see the details, or the pictures again. `screen` is how large that is what is chosen.
pub fn show(
    ui: &mut Ui,
    place: Rect,
    line: Line,
    (chosen, uses): (&mut Chosen, Uses),
    (words, has_more, screen): (&Words, bool, Option<(u32, u32)>),
) -> bool {
    let (icon, name) = about(line, has_more);
    let is_mirrored = words.is_from_right();
    let response = (line == Line::More).then(|| {
        let whole = place.expand2(vec2(10.0, -4.0));
        let response = button(ui, "more", whole, false);
        told(ui, &response, whole, words.say(name));
        response
    });
    let text = layout_line(ui, words.say(name), &TEXT, 0.5 * place.width());
    let (sign, left) = if is_mirrored {
        (place.max.x - 10.0, place.max.x - 32.0 - text.size.x)
    } else {
        (place.min.x + 10.0, place.min.x + 32.0)
    };
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    ui.painter().icon(vec2(sign, place.center().y), 18.0, icon, quiet);
    ui.painter().text(vec2(left.round(), (place.center().y - 0.5 * text.size.y).round()), &text, ink);
    if let Some(response) = response {
        let way = if is_mirrored { -1.0 } else { 1.0 };
        let end = if is_mirrored { place.min.x + 8.0 } else { place.max.x - 8.0 };
        arrow(ui, vec2(end, place.center().y), vec2(if has_more { -way } else { way }, 0.0), quiet);
        return response.clicked;
    }
    let details = &mut chosen.details;
    let at = (place, words);
    match line {
        Line::Uses => {
            let mut is = chosen.uses.any();
            if switch(ui, at, name, &mut is) {
                let clipboard = chosen.uses.clipboard;
                chosen.uses = Uses { clipboard, ..if is { uses } else { Uses::default() } };
            }
        }
        Line::Clipboard => drop(switch(ui, at, name, &mut chosen.uses.clipboard)),
        Line::Remembers => drop(switch(ui, at, name, &mut chosen.remembers)),
        Line::Sound => drop(switch(ui, at, name, &mut chosen.sound)),
        Line::Microphone => drop(switch(ui, at, name, &mut chosen.microphone)),
        Line::Pointer => drop(switch(ui, at, name, &mut chosen.pointer)),
        Line::Rate => number(ui, at, name, (&VIDEO_RATE, &mut details.rate), ("", |rate| rate.to_string())),
        Line::Quality => number(ui, at, name, (&VIDEO_QUALITY, &mut details.quality), ("", percent)),
        Line::Size => number(
            ui,
            at,
            name,
            (&VIDEO_SIZE, &mut details.size),
            ("%", |now| match screen {
                Some(size) => {
                    let (wide, high) = Details { size: now, ..Details::default() }.fitting(size);
                    format!("{wide} × {high}")
                }
                None => percent(now),
            }),
        ),
        Line::Files => {
            let names = [to_say("The best one"), "MP4", "WebM"];
            choice(ui, at, name, (&VIDEO_FILES, &mut details.files), &names);
        }
        Line::After => number(
            ui,
            at,
            name,
            (&VIDEO_AFTER, &mut details.after),
            ("", |after| match after {
                0 => words.say("At once").to_string(),
                after => words.fill(to_say("{number} s"), &[("number", &after.to_string())]),
            }),
        ),
        Line::Keeps => drop(switch(ui, at, name, &mut chosen.keeps)),
        Line::More => {}
    }
    false
}

fn percent(now: i64) -> String {
    format!("{now} %")
}

fn number(
    ui: &mut Ui,
    (place, words): (Rect, &Words),
    name: &str,
    (setting, now): (&Setting<Number>, &mut i64),
    (unit, said): (&str, impl FnOnce(i64) -> String),
) {
    const AMOUNT: f32 = 92.0;
    const APART: f32 = 14.0;
    let is_mirrored = words.is_from_right();
    let wide = (0.5 * place.width()).min(300.0);
    let left = if is_mirrored { place.min.x + AMOUNT + APART } else { place.max.x - AMOUNT - APART - wide };
    let (id, range) = (ui.name(("number", name)), setting.kind.least..=setting.kind.most);
    ui.at(id, rect(left, place.min.y + 0.5 * (place.height() - RULED_HIGH) + 1.0, wide, RULED_HIGH), |ui| {
        ruled(ui, words.say(name), now, (range, unit), wide);
    });
    let text = layout_line(ui, &said(*now), &TEXT, AMOUNT);
    let left = if is_mirrored { place.min.x } else { place.max.x - text.size.x };
    let ink = ui.surface.text();
    ui.painter().text(vec2(left.round(), (place.center().y - 0.5 * text.size.y).round()), &text, ink);
}

fn switch(ui: &mut Ui, (place, words): (Rect, &Words), name: &str, is: &mut bool) -> bool {
    let before = *is;
    let left = if words.is_from_right() { place.min.x } else { place.max.x - SWITCH.x };
    let (id, accent) = (ui.name(("line", name)), ui.ctx.theme.accent);
    ui.at(id, Rect::from_min_size(vec2(left, place.center().y - 0.5 * SWITCH.y), SWITCH), |ui| {
        ui.add(Toggle::new(words.say(name), is).hide_label().tint(accent).scale(0.86));
    });
    *is != before
}

fn choice<T: Copy + PartialEq + 'static>(
    ui: &mut Ui,
    (place, words): (Rect, &Words),
    name: &str,
    (setting, now): (&Setting<Choice<T>>, &mut T),
    names: &[&str],
) where
    Choice<T>: Kind<Is = T>,
{
    let all = setting.kind.0;
    let mut at = all.iter().position(|(_, one)| one == now).unwrap_or_default();
    let id = ui.name(("choice", name));
    // At the end of the line, as the switches are. How long it is shows only once it is laid out.
    let used: f32 = ui.ctx.get(id);
    let free = (0.72 * place.width()).max(used);
    let left = if words.is_from_right() { place.min.x } else { place.max.x - used };
    let placed = ui.at(id.with("controls"), rect(left, place.center().y - 0.5 * BUTTONS, free, BUTTONS), |ui| {
        ui.row(|ui| {
            if one_of(ui, words, words.say(name), &mut at, names) {
                *now = all[at].1;
            }
        })
    });
    let long = placed.inner.rect.width();
    if (long - used).abs() > 0.5 {
        ui.ctx.set(id, long);
        ui.ctx.request_relayout();
    }
}
