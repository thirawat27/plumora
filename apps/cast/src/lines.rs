//! What can be turned on and off below the pictures, and the details of a video.

use alovira::{Icon, Rect, TextStyle, Toggle, Ui, icons, rect, vec2};
use plumora_look::link::Uses;
use plumora_look::settings::{Choice, Kind, Setting, VIDEO_AFTER, VIDEO_FILES, VIDEO_QUALITY, VIDEO_RATE, VIDEO_SIZE};
use plumora_look::words::{Words, to_say};
use plumora_look::{arrow, button, layout_line, one_of, told};

use crate::chosen::Chosen;

pub const LINE: f32 = 46.0;
const TEXT: TextStyle = TextStyle::new(14.0).max_lines(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Uses,
    Remembers,
    Sound,
    Microphone,
    Pointer,
    Rate,
    Quality,
    Size,
    Files,
    After,
    /// Shows the details of a video, or the pictures again.
    More,
}

fn about(line: Line, has_more: bool) -> (Icon, &'static str) {
    match line {
        Line::Uses => (icons::MOUSE, to_say("It can use the mouse and the keyboard")),
        Line::Remembers => (icons::CHECK, to_say("Allow it the next time without asking")),
        Line::Sound => (icons::SPEAKER, to_say("With what the computer plays")),
        Line::Microphone => (icons::MICROPHONE, to_say("With the microphone")),
        Line::Pointer => (icons::MOUSE, to_say("With the pointer")),
        Line::Rate => (icons::VIDEO, to_say("Frames in a second")),
        Line::Quality => (icons::SPARKLES, to_say("Quality")),
        Line::Size => (icons::EXPAND, to_say("Size")),
        Line::Files => (icons::FILM, to_say("Kind of the file")),
        Line::After => (icons::TIMER, to_say("Begins")),
        Line::More if has_more => (icons::SLIDERS, to_say("Back to the pictures")),
        Line::More => (icons::SLIDERS, to_say("More choices")),
    }
}

/// Says whether somebody wants to see the details, or the pictures again.
pub fn show(
    ui: &mut Ui,
    place: Rect,
    line: Line,
    (chosen, uses): (&mut Chosen, Uses),
    (words, has_more): (&Words, bool),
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
                chosen.uses = if is { uses } else { Uses::default() };
            }
        }
        Line::Remembers => drop(switch(ui, at, name, &mut chosen.remembers)),
        Line::Sound => drop(switch(ui, at, name, &mut chosen.sound)),
        Line::Microphone => drop(switch(ui, at, name, &mut chosen.microphone)),
        Line::Pointer => drop(switch(ui, at, name, &mut chosen.pointer)),
        Line::Rate => choice(ui, at, name, (&VIDEO_RATE, &mut details.rate), &["30", "60", "24", "15"]),
        Line::Quality => {
            let names = [to_say("Usual"), to_say("Best"), to_say("Small files")];
            choice(ui, at, name, (&VIDEO_QUALITY, &mut details.quality), &names);
        }
        Line::Size => {
            let names = [to_say("As on the screen"), "1440p", "1080p", "720p"];
            choice(ui, at, name, (&VIDEO_SIZE, &mut details.size), &names);
        }
        Line::Files => {
            let names = [to_say("The best one"), "MP4", "WebM"];
            choice(ui, at, name, (&VIDEO_FILES, &mut details.files), &names);
        }
        Line::After => {
            let names = [to_say("At once"), to_say("3 seconds"), to_say("5 seconds"), to_say("10 seconds")];
            choice(ui, at, name, (&VIDEO_AFTER, &mut details.after), &names);
        }
        Line::More => {}
    }
    false
}

fn switch(ui: &mut Ui, (place, words): (Rect, &Words), name: &str, is: &mut bool) -> bool {
    let (wide, before) = (48.0, *is);
    let left = if words.is_from_right() { place.min.x } else { place.max.x - wide };
    let (id, accent) = (ui.name(("line", name)), ui.ctx.theme.accent);
    ui.at(id, rect(left, place.min.y + 9.0, wide, LINE - 18.0), |ui| {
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
    let placed = ui.at(id.with("controls"), rect(left, place.min.y + 4.0, free, LINE - 8.0), |ui| {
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
