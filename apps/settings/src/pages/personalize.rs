//! Light and dark, the wallpaper and the icons.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Motion, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::settings::{
    ACCENT, BARS, BLUR, DARK, DESKTOP_CLOCK, DESKTOP_ICONS, DESKTOP_THINGS, FONT, GUESTS, ICONS, SHELF_EDGE, SIMPLE,
    Thing, WALLPAPER,
};
use plumora_look::words::to_say;
use plumora_look::{accent_colors, button, layout};

use crate::command::is_there;
use crate::here::Here;
use crate::rows::{
    BETWEEN, card, choice, colors, file as file_row, ground, noted_choice, one_of, one_of_names, row, switch, theme,
    toggle,
};
use crate::{looks, small};

const LIGHT_NAME: &str = to_say("Light mode");
const DARK_NAME: &str = to_say("Dark mode");
const ACCENT_NAME: &str = to_say("Accent color");
const BLUR_NAME: &str = to_say("See-through panels");
const SIMPLE_NAME: &str = to_say("Draw less, for slow computers");
const WALLPAPER_NAME: &str = to_say("Wallpaper");
const COLOR_NAME: &str = to_say("Color of the wallpaper");
const ICONS_NAME: &str = to_say("Icons");
const FONT_NAME: &str = to_say("Font");
const GUESTS_NAME: &str = to_say("Programs look like the desktop");
const FILE_NAME: &str = to_say("Picture");
const DESKTOP_NAME: &str = to_say("Files on the desktop");
const CLOCK_NAME: &str = to_say("Clock on the desktop");
const THINGS_NAME: &str = to_say("Things on the desktop");
const SHELF_NAME: &str = to_say("Shelf for files, pictures and texts");

pub const FINDS: &[&str] = &[
    LIGHT_NAME,
    DARK_NAME,
    ACCENT_NAME,
    BLUR_NAME,
    SIMPLE_NAME,
    WALLPAPER_NAME,
    COLOR_NAME,
    FILE_NAME,
    ICONS_NAME,
    FONT_NAME,
    GUESTS_NAME,
    looks::NAME,
    DESKTOP_NAME,
    CLOCK_NAME,
    SHELF_NAME,
    THINGS_NAME,
];

const COLORS: [&str; 6] = ["#6A57D5", "#2F6FE4", "#0E8A8A", "#2A8C4A", "#C4377A", "#4A4C57"];

pub fn draw(ui: &mut Ui, here: &mut Here) {
    modes(ui, here);
    ui.space(BETWEEN - ui.spacing);
    here.part(ui, to_say("Colors"));
    card(ui, here, |ui, here| {
        accents(ui, here);
        switch(ui, here, BLUR_NAME, to_say("What is behind shines through, blurred"), &BLUR);
        let names = [to_say("By itself"), to_say("Always"), to_say("Never")];
        choice(ui, here, SIMPLE_NAME, &SIMPLE, &names);
    });
    here.part(ui, to_say("Wallpaper, icons and font"));
    card(ui, here, |ui, here| {
        wallpaper(ui, here);
        theme(ui, here, ICONS_NAME, &ICONS, "index.theme", "Plumora");
        font(ui, here);
        let note = if *here.computer.has_gsettings.get_or_insert_with(|| is_there("gsettings")) {
            to_say("Those of GTK, Qt and others get the same colors, font and icons")
        } else {
            to_say("Those of GTK need the program gsettings for it, which is not there")
        };
        switch(ui, here, GUESTS_NAME, note, &GUESTS);
    });
    here.part(ui, to_say("Desktop"));
    card(ui, here, |ui, here| {
        switch(ui, here, DESKTOP_NAME, to_say("Shows what is in the desktop folder"), &DESKTOP_ICONS);
        switch(ui, here, CLOCK_NAME, to_say("Large, with the date"), &DESKTOP_CLOCK);
        let note = to_say("It comes when you pull something to this edge, and with its key");
        let names = [to_say("Left"), to_say("Right"), to_say("Only with the key")];
        noted_choice(ui, here, SHELF_NAME, note, &SHELF_EDGE, &names);
    });
    card(ui, here, things);
    card(ui, here, looks::draw);
}

/// The cards on the wallpaper. The desktop finds a place for each, and there they can be pulled to another one.
fn things(ui: &mut Ui, here: &mut Here) {
    let (name, note) = (here.say(THINGS_NAME), here.say("Right-click the desktop to put them where you want them"));
    row(ui, here, &name, &note, |_, _| {});
    let all = [
        (Thing::Calendar, to_say("Calendar"), to_say("The month, with today in it")),
        (Thing::Coming, to_say("Next events"), to_say("What is planned in your calendar")),
        (Thing::Music, to_say("Music"), to_say("What is playing, with its buttons")),
        (Thing::Computer, to_say("This computer"), to_say("How busy the processor, the memory and the disk are")),
        (Thing::Note(1), to_say("Note"), to_say("You write on it right there, and its text is kept when it goes")),
    ];
    for (thing, name, note) in all {
        let there = here.desktop.settings.get(&DESKTOP_THINGS);
        // There can be several notes, and all of them go together.
        let is_it = |one: &Thing| *one == thing || one.is_note() && thing.is_note();
        let (name, note) = (here.say(name), here.say(note));
        row(ui, here, &name, &note, |ui, here| {
            let Some(is) = toggle(ui, &name, there.iter().any(is_it)) else { return };
            let others = there.iter().copied().filter(|one| !is_it(one));
            let new: Vec<String> = others.chain(is.then_some(thing)).map(Thing::word).collect();
            here.set_written(DESKTOP_THINGS.name, new.join(","));
        });
    }
}

fn font(ui: &mut Ui, here: &mut Here) {
    // It looks through all fonts, so it is asked once.
    let known = here.computer.fonts.get_or_insert_with(|| ui.ctx.text.families()).clone();
    let name = here.say(FONT_NAME);
    one_of_names(ui, here, &name, &FONT, known, FONT.kind.0);
}

/// Two small desktops to choose from.
pub fn modes(ui: &mut Ui, here: &mut Here) {
    const GAP: f32 = 14.0;
    const AROUND: f32 = 6.0;
    const NAME: f32 = 40.0;
    let is_dark = here.desktop.settings.get(&DARK);
    let bars = here.desktop.settings.get(&BARS);
    let wide = 0.5 * (ui.available_width() - GAP);
    let high = (0.57 * (wide - 2.0 * AROUND)).min(190.0);
    let whole = ui.allocate(vec2(ui.available_width(), high + AROUND + NAME));
    for (number, name) in [LIGHT_NAME, DARK_NAME].into_iter().enumerate() {
        let dark = number == 1;
        let left = if dark == here.is_mirrored { whole.min.x } else { whole.max.x - wide };
        let place = rect(left, whole.min.y, wide, whole.height());
        ground(ui, place);
        let response = button(ui, name, place, false);
        let inner = rect(place.min.x + AROUND, place.min.y + AROUND, wide - 2.0 * AROUND, high);
        small::desktop(ui, here, inner, dark, &bars);
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(is_dark == dark)), Motion::SMOOTH);
        let accent = ui.ctx.theme.accent.fade(part);
        ui.painter().stroke(place, 12.0, 2.0, accent);
        let name = here.say(name);
        let text = layout(ui, &name, &TextStyle::new(14.5).weight(Weight::Semibold).max_lines(1), None);
        let ink = ui.surface.text();
        let left = if here.is_mirrored { place.max.x - 14.0 - text.size.x } else { place.min.x + 14.0 };
        ui.painter().text(vec2(left, place.max.y - 0.5 * (NAME + text.size.y)), &text, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Radio, place, name.as_str()).toggled(is_dark == dark));
        if response.clicked && is_dark != dark {
            here.set_switch(&DARK, dark);
        }
    }
}

pub fn accents(ui: &mut Ui, here: &mut Here) {
    let names = [
        to_say("Purple"),
        to_say("Blue"),
        to_say("Teal"),
        to_say("Green"),
        to_say("Orange"),
        to_say("Pink"),
        to_say("Gray"),
    ];
    let known = ACCENT.kind.0;
    let all: Vec<_> =
        known.iter().zip(names).map(|((_, accent), name)| (accent_colors(*accent)[0], here.say(name))).collect();
    let now = here.desktop.settings.get(&ACCENT);
    let name = here.say(ACCENT_NAME);
    row(ui, here, &name, "", |ui, here| {
        if let Some(place) = colors(ui, here, &all, known.iter().position(|(_, one)| *one == now)) {
            here.set_choice(&ACCENT, place);
        }
    });
}

pub fn wallpaper(ui: &mut Ui, here: &mut Here) {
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
        row(ui, here, &name, "", |ui, here| {
            let named = |color: &str| u32::from_str_radix(&color[1..], 16).unwrap_or_default();
            let all = COLORS.map(|color| (Color::hex(named(color)), color.to_string()));
            let chosen = COLORS.iter().position(|color| now.eq_ignore_ascii_case(color));
            if let Some(place) = colors(ui, here, &all, chosen) {
                here.set_text(&WALLPAPER, COLORS[place]);
            }
        });
    }
    if place == 3 {
        file(ui, here, &now);
    }
}

fn file(ui: &mut Ui, here: &mut Here, now: &str) {
    let name = here.say(FILE_NAME);
    if let Some(path) = file_row(ui, here, &name, if now.contains('/') { now } else { "" }) {
        here.set_text(&WALLPAPER, &path);
    }
}
