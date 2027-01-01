//! What a key of the keyboard on the screen looks like, and what it is called.

use std::borrow::Cow;

use alovira::text::TextAlign;
use alovira::{Color, Icon, Rect, TextStyle, Ui, icons};
use plumora_surface::{Key, Stroke};
use plumora_words::to_say;

use super::rows::{Page, Part, shown};
use crate::desktop::Desktop;
use crate::parts::panel;
use crate::text::layout;

const ROUND: f32 = 9.0;

const SHIFT: Icon = Icon::line("Shift", "M12 4.5L4.8 12H8.6V19H15.4V12H19.2Z");
const CAPS: Icon = Icon::line("Shift", "M12 3L4.8 10.5H8.6V16H15.4V10.5H19.2ZM8.6 20H15.4").weight(2.2);
const BACK: Icon = Icon::line("Backspace", "M9 5.5H20.5V18.5H9L3 12ZM11.8 9.3L17 14.7M17 9.3L11.8 14.7");
const ENTER: Icon = Icon::line("Enter", "M20 6V13H5M9 9L5 13L9 17");
const WORLD: Icon = Icon::line(
    "Language",
    "M12 3.5A8.5 8.5 0 1 0 12 20.5A8.5 8.5 0 1 0 12 3.5M3.5 12H20.5M12 3.5Q7.5 12 12 20.5M12 3.5Q16.5 12 12 20.5",
);
const HIDE: Icon =
    Icon::line("Close", "M4 4.5H20V14H4ZM7.5 8H7.6M12 8H12.1M16.5 8H16.6M8.5 11H15.5M9 17.5L12 20.5L15 17.5");

pub struct Look<'a> {
    pub is_pressed: bool,
    /// It is held for the next key.
    pub is_on: bool,
    pub is_shifted: bool,
    pub is_locked: bool,
    /// The name of the layout.
    pub layout: &'a str,
}

enum Face<'a> {
    Text(Cow<'a, str>, f32),
    Icon(Icon),
}

/// A sign that lies over or below another one has nothing to stand on.
fn alone(sign: char) -> String {
    let needs_one = matches!(sign,
        '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5c7}' | '\u{64b}'..='\u{65f}' | '\u{901}'..='\u{903}'
        | '\u{93e}'..='\u{94d}' | '\u{e31}' | '\u{e34}'..='\u{e3a}' | '\u{e47}'..='\u{e4e}');
    match sign {
        // Between two letters that are not to be written as one.
        '\u{200c}' => "◌¦◌".to_string(),
        _ if needs_one => format!("◌{sign}"),
        _ => sign.to_string(),
    }
}

fn face<'a>(part: &Part, look: &Look<'a>) -> Face<'a> {
    let word = |word: &'static str| Face::Text(word.into(), 14.0);
    match part {
        Part::Sign(signs) => {
            let sign = shown(signs, look.is_shifted).map(|(sign, _)| alone(sign));
            Face::Text(sign.unwrap_or_default().into(), 21.0)
        }
        Part::Key(Key::Backspace) => Face::Icon(BACK),
        Part::Key(Key::Enter) => Face::Icon(ENTER),
        Part::Key(Key::Left) => Face::Icon(icons::CHEVRON_LEFT),
        Part::Key(Key::Right) => Face::Icon(icons::CHEVRON_RIGHT),
        Part::Key(Key::Up) => Face::Icon(icons::CHEVRON_UP),
        Part::Key(Key::Down) => Face::Icon(icons::CHEVRON_DOWN),
        Part::Key(key) => word(key_name(*key)),
        Part::Space => Face::Text(look.layout.into(), 13.0),
        Part::Shift => Face::Icon(if look.is_locked { CAPS } else { SHIFT }),
        Part::Ctrl => word("Ctrl"),
        Part::Alt => word("Alt"),
        Part::To(Page::Letters) => word("ABC"),
        Part::To(Page::Signs) => word("?123"),
        Part::To(Page::Others) => word("Ctrl ~"),
        Part::Language => Face::Icon(WORLD),
        Part::Hide => Face::Icon(HIDE),
    }
}

/// As it stands on a real keyboard.
fn key_name(key: Key) -> &'static str {
    match key {
        Key::Escape => "Esc",
        Key::Tab => "Tab",
        Key::Home => "Home",
        Key::End => "End",
        Key::Delete => "Del",
        _ => "",
    }
}

/// For somebody who hears it.
pub fn name<'a>(part: &Part, is_shifted: bool, desktop: &'a Desktop) -> Cow<'a, str> {
    let word = match part {
        Part::Sign(signs) => {
            return shown(signs, is_shifted).map(|(sign, _)| sign.to_string()).unwrap_or_default().into();
        }
        Part::Key(Key::Backspace) => to_say("Delete backwards"),
        Part::Key(Key::Enter) => to_say("New line"),
        Part::Key(Key::Left) => to_say("To the left"),
        Part::Key(Key::Right) => to_say("To the right"),
        Part::Key(Key::Up) => to_say("Up"),
        Part::Key(Key::Down) => to_say("Down"),
        Part::Key(key) => return key_name(*key).into(),
        Part::Space => to_say("Space"),
        Part::Shift => to_say("Shift"),
        Part::Ctrl => to_say("Ctrl"),
        Part::Alt => to_say("Alt"),
        Part::To(Page::Letters) => to_say("Letters"),
        Part::To(Page::Signs) => to_say("Numbers and signs"),
        Part::To(Page::Others) => to_say("More signs and keys"),
        Part::Language => to_say("Next language"),
        Part::Hide => to_say("Close the keyboard"),
    };
    desktop.words.say(word).into()
}

pub fn show_cap(ui: &mut Ui, part: &Part, place: Rect, look: &Look, _: &Desktop) {
    let is_dark = ui.ctx.theme.dark;
    let is_light = matches!(part, Part::Sign(_) | Part::Space);
    let (accent, ink) = (ui.ctx.theme.accent, ui.surface.text());
    let ground = match (look.is_on, is_light, is_dark) {
        (true, ..) => accent,
        (_, true, false) => Color::WHITE.fade(0.92),
        (_, true, true) => Color::WHITE.fade(0.17),
        (_, false, false) => Color::hex(0x2A_1E_5C).fade(0.10),
        (_, false, true) => Color::WHITE.fade(0.07),
    };
    let ground = if look.is_pressed && !look.is_on { accent.fade(0.45) } else { ground };
    if !is_dark && is_light {
        ui.painter().fill(place.translate(alovira::vec2(0.0, 1.0)), ROUND, Color::hex(0x2A_1E_5C).fade(0.14));
    }
    ui.painter().fill(place, ROUND, ground);
    let ink = if look.is_on { Color::WHITE } else { ink };
    match face(part, look) {
        Face::Icon(icon) => ui.painter().icon(place.center(), 22.0, icon, ink),
        Face::Text(text, size) => {
            let ink = if *part == Part::Space { ui.surface.secondary() } else { ink };
            write(ui, place, &text, size.min(0.5 * place.height()), ink);
        }
    }
}

fn write(ui: &mut Ui, place: Rect, text: &str, size: f32, ink: Color) {
    let style = TextStyle::new(size).align(TextAlign::Center).max_lines(1);
    let text = layout(ui, text, &style, Some(place.width()));
    ui.painter().text_centered(place, &text, ink, 1.0);
}

/// The signs of a key that is held.
pub fn show_choices(ui: &mut Ui, places: &[Rect], choices: &[(char, Stroke)], at: usize) {
    let (Some(first), Some(last)) = (places.first(), places.last()) else { return };
    panel(ui, Rect::from_min_max(first.min, last.max).expand(3.0), 12.0);
    for (number, (place, (sign, _))) in places.iter().zip(choices).enumerate() {
        let is_on = number == at;
        if is_on {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(*place, ROUND, accent);
        }
        let ink = if is_on { Color::WHITE } else { ui.surface.text() };
        write(ui, *place, &alone(*sign), 21.0, ink);
    }
}
