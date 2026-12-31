//! Light and dark, the wallpaper and the icons.

use std::path::Path;

use alovira::{Color, Corners, Rect, ResponseExt, TextField, TextStyle, Ui, Weight, Widgets, rect, vec2};
use plumora_look::settings::{BLUR, DARK, WALLPAPER};
use plumora_look::words::to_say;
use plumora_look::{button, layout};

use crate::here::Here;
use crate::rows::{card, one_of, row, switch};

const LIGHT_NAME: &str = to_say("Light");
const DARK_NAME: &str = to_say("Dark");
const BLUR_NAME: &str = to_say("See-through panels");
const WALLPAPER_NAME: &str = to_say("Wallpaper");
const COLOR_NAME: &str = to_say("Color of the wallpaper");
const FILE_NAME: &str = to_say("Picture");

pub const FINDS: &[&str] = &[LIGHT_NAME, DARK_NAME, BLUR_NAME, WALLPAPER_NAME, COLOR_NAME, FILE_NAME];

const COLORS: [&str; 6] = ["#6A57D5", "#2F6FE4", "#0E8A8A", "#2A8C4A", "#C4377A", "#4A4C57"];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    ui.space(2.0);
    modes(ui, here);
    ui.space(8.0);
    card(ui, here, |ui, here| {
        switch(ui, here, BLUR_NAME, to_say("What is behind shines through, blurred"), &BLUR);
    });
    card(ui, here, wallpaper);
}

/// Two small desktops to choose from.
fn modes(ui: &mut Ui, here: &mut Here) {
    const GAP: f32 = 12.0;
    let is_dark = here.desktop.settings.get(&DARK);
    let wide = 0.5 * (ui.available_width() - GAP);
    let whole = ui.allocate(vec2(ui.available_width(), (0.52 * wide).min(170.0) + 40.0));
    for (number, name) in [LIGHT_NAME, DARK_NAME].into_iter().enumerate() {
        let dark = number == 1;
        let is_left = dark == here.is_mirrored;
        let left = if is_left { whole.min.x } else { whole.max.x - wide };
        let place = rect(left, whole.min.y, wide, whole.height());
        let response = button(ui, name, place, is_dark == dark);
        let picture = Rect::from_min_max(place.min + vec2(8.0, 8.0), place.max - vec2(8.0, 36.0));
        small_desktop(ui, picture, dark);
        if is_dark == dark {
            let accent = ui.ctx.theme.accent;
            ui.painter().stroke(place, Corners::Round(12.0), 2.0, accent);
        }
        let text = here.say(name);
        let text = layout(ui, &text, &TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1), None);
        let ink = ui.surface.text();
        ui.painter().text(vec2(place.center().x - 0.5 * text.size.x, place.max.y - 28.0), &text, ink);
        if response.clicked && is_dark != dark {
            here.set_switch(&DARK, dark);
        }
    }
}

fn small_desktop(ui: &mut Ui, place: Rect, dark: bool) {
    let [sky, window, side, text] = if dark {
        [0x24_1B_4D, 0x3A_3B_45, 0x2C_2D_35, 0x9A_9C_A8]
    } else {
        [0xC9_C2_F5, 0xFF_FF_FF, 0xEC_EC_F2, 0xC4_C5_CF]
    };
    let accent = ui.ctx.theme.accent;
    let (w, h) = (place.width(), place.height());
    let at = |x: f32, y: f32, wide: f32, high: f32| rect(place.min.x + x * w, place.min.y + y * h, wide * w, high * h);
    let mut painter = ui.painter();
    painter.fill(place, Corners::Round(8.0), Color::hex(sky));
    painter.fill(at(0.2, 0.14, 0.6, 0.58), Corners::Round(5.0), Color::hex(window));
    painter.fill(at(0.2, 0.14, 0.17, 0.58), Corners::Round(5.0), Color::hex(side));
    for (number, wide) in [0.3, 0.24, 0.27].into_iter().enumerate() {
        painter.fill(at(0.42, 0.25 + 0.1 * number as f32, wide, 0.035), Corners::Capsule, Color::hex(text));
    }
    painter.fill(at(0.64, 0.58, 0.12, 0.07), Corners::Capsule, accent);
    painter.fill(at(0.03, 0.83, 0.94, 0.12), Corners::Round(4.0), Color::hex(window));
    painter.fill(at(0.06, 0.86, 0.035, 0.06), Corners::Capsule, accent);
}

fn wallpaper(ui: &mut Ui, here: &mut Here) {
    let now = here.desktop.settings.get(&WALLPAPER);
    let mut place = match now.as_str() {
        "Plumora" => 0,
        "Sky" => 1,
        color if color.starts_with('#') => 2,
        _ => 3,
    };
    let names = [to_say("Plumora"), to_say("Sky by the time of day"), to_say("One color"), to_say("Own picture")];
    let name = here.say(WALLPAPER_NAME);
    let field = ui.name("file");
    // The setting only changes with a picture that is there, so the page has to keep what was chosen.
    let mut is_asked: bool = ui.ctx.get(field);
    if is_asked {
        place = 3;
    }
    row(ui, here, &name, "", |ui, here| {
        if one_of(ui, here, &name, &mut place, &names) {
            is_asked = place == 3;
            match place {
                0 => here.set_text(&WALLPAPER, "Plumora"),
                1 => here.set_text(&WALLPAPER, "Sky"),
                2 => here.set_text(&WALLPAPER, COLORS[0]),
                _ => {}
            }
            ui.ctx.set(field, is_asked);
        }
    });
    if place == 2 {
        let name = here.say(COLOR_NAME);
        row(ui, here, &name, "", |ui, here| colors(ui, here, &now));
    }
    if place == 3 {
        file(ui, here, &now);
    }
}

fn colors(ui: &mut Ui, here: &mut Here, now: &str) {
    for color in COLORS {
        let place = ui.allocate(vec2(28.0, 28.0));
        let response = ui.interact(ui.id().with(color), place, alovira::Sense::Click);
        let shown = u32::from_str_radix(&color[1..], 16).unwrap_or_default();
        ui.painter().fill(place.shrink(2.0), Corners::Capsule, Color::hex(shown));
        if now.eq_ignore_ascii_case(color) {
            let ink = ui.surface.text();
            ui.painter().stroke(place, Corners::Capsule, 2.0, ink);
        }
        ui.focusable(&response);
        ui.focus_ring(response.id, place, 14.0);
        if response.clicked {
            here.set_text(&WALLPAPER, color);
        }
    }
}

fn file(ui: &mut Ui, here: &mut Here, now: &str) {
    let id = ui.name("path");
    let mut path: String = ui.ctx.get(id);
    if path.is_empty() && now.contains('/') {
        path = now.to_string();
    }
    let name = here.say(FILE_NAME);
    let is_wrong = !path.is_empty() && !Path::new(&path).is_file();
    let note = if is_wrong { here.say("There is no such file") } else { String::new() };
    row(ui, here, &name, &note, |ui, here| {
        let hint = here.say("Where the picture is, such as /home/me/sea.jpg");
        let field = ui.add(TextField::new(hint.as_str(), &mut path).width(280.0));
        let use_it = here.say("Use");
        let is_sent = field.submitted(ui) || ui.button(&*use_it).clicked;
        if is_sent && Path::new(&path).is_file() {
            here.set_text(&WALLPAPER, &path);
        }
    });
    ui.ctx.set(id, path);
}
