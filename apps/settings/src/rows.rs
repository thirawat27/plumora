//! The rows of a page: a name, and at the other end what changes it.

use std::path::Path;

use alovira::access::{AccessNode, Role};
use alovira::{
    Banner, Button, Color, ComboBox, Corners, Icon, Insets, Motion, Rect, ResponseExt, Sense, Slider, TextField,
    TextStyle, Toggle, Ui, Vec2, Weight, Widgets, rect, vec2,
};
pub use plumora_look::ground;
use plumora_look::programs::{home, themes};
use plumora_look::settings::{Choice, Kind, Named, Number, Setting, Switch, Text};
use plumora_look::{around, button, layout, told_text};

use crate::here::Here;
use crate::service::Why;

const HIGH: f32 = 52.0;
const HIGH_WITH_NOTE: f32 = 62.0;
const NAME: TextStyle = TextStyle::new(14.5);
const NOTE: TextStyle = TextStyle::new(12.5);
const COMBO: f32 = 200.0;
const SLIDER: f32 = 230.0;
/// Of a card, and between it and what is in it.
const CORNERS: f32 = 12.0;
const PADDING: f32 = 16.0;
/// Between two controls of a row.
const APART: f32 = 8.0;
/// Between two cards.
pub const BETWEEN: f32 = 12.0;

/// Rows that belong together.
pub fn card(ui: &mut Ui, here: &mut Here, rows: impl FnOnce(&mut Ui, &mut Here)) {
    here.is_first = true;
    let id = ui.name("card");
    // Its ground comes first, so it is as high as in the last picture.
    let high: f32 = ui.ctx.get(id);
    let start = ui.cursor();
    ground(ui, rect(start.x, start.y, ui.available_width(), high));
    let spacing = std::mem::replace(&mut ui.spacing, 0.0);
    let placed = ui.padded(Insets::symmetric(PADDING, 0.0), |ui| rows(ui, here));
    if (placed.rect.height() - high).abs() > 0.5 {
        ui.ctx.set(id, placed.rect.height());
        ui.ctx.request_relayout();
    }
    ui.space(BETWEEN);
    ui.spacing = spacing;
}

/// A name with whatever changes it.
pub fn row<R>(
    ui: &mut Ui,
    here: &mut Here,
    name: &str,
    note: &str,
    controls: impl FnOnce(&mut Ui, &mut Here) -> R,
) -> R {
    const GAP: f32 = 16.0;
    let id = ui.name(("row", name));
    let high = if note.is_empty() { HIGH } else { HIGH_WITH_NOTE };
    let place = ui.allocate(vec2(ui.available_width(), high));
    if !std::mem::take(&mut here.is_first) {
        let line = rect(place.min.x, place.min.y, place.width(), 1.0);
        let color = ui.surface.separator();
        ui.painter().fill(line, 0.0, color);
    }
    let is_marked = here.mark.is_some_and(|mark| here.desktop.words.say(mark) == name);
    let light = ui.ctx.animate(id.with("mark"), if is_marked { 0.14 } else { 0.0 }, Motion::SMOOTH);
    if light > 0.001 {
        let color = ui.ctx.theme.accent.fade(light);
        ui.painter().fill(place.expand2(vec2(8.0, -4.0)), Corners::Round(10.0), color);
    }

    let used: Vec2 = ui.ctx.get(id);
    let room = (place.width() - used.x - GAP).max(0.3 * place.width());
    let ink = [ui.surface.text(), ui.surface.secondary()];
    let mut texts = vec![layout(ui, name, &NAME.max_lines(1), Some(room))];
    if !note.is_empty() {
        texts.push(layout(ui, note, &NOTE.max_lines(1), Some(room)));
    }
    let mut top = place.center().y - 0.5 * texts.iter().map(|text| text.size.y).sum::<f32>();
    for (text, ink) in texts.iter().zip(ink) {
        let left = if here.is_mirrored { place.max.x - text.size.x } else { place.min.x };
        ui.painter().text(vec2(left, top), text, ink);
        top += text.size.y;
    }

    // It gets all of the room, or what adapts to it stays as small as at first.
    let free = (0.7 * place.width()).max(used.x);
    let left = if here.is_mirrored { place.min.x } else { place.max.x - used.x };
    let area = Rect::from_min_max(vec2(left, place.center().y - 0.5 * used.y), vec2(left + free, place.max.y));
    if !note.is_empty() {
        told_text(ui, ("note", name), place, note);
    }
    let described = ui.ctx.described();
    let placed = ui.at(id.with("controls"), area, |ui| {
        ui.spacing = APART;
        ui.row(|ui| controls(ui, here))
    });
    ui.ctx.name_described(described, name);
    let size = placed.inner.rect.size();
    if (size.x - used.x).abs() > 0.5 || (size.y - used.y).abs() > 0.5 {
        ui.ctx.set(id, size);
        ui.ctx.request_relayout();
    }
    placed.inner.inner
}

/// One of several things with the same buttons. So that a reader says which one they belong to, it says the name as well.
pub fn thing(ui: &mut Ui, here: &mut Here, name: &str, note: &str, controls: impl FnOnce(&mut Ui, &mut Here)) {
    let id = ui.name(("thing", name));
    let place = Rect::from_min_size(ui.cursor(), vec2(ui.available_width(), HIGH));
    ui.describe(|| AccessNode::new(id, Role::Label, place, name));
    row(ui, here, name, note, controls);
}

/// A button with only a picture, which says what it is for.
pub fn sign(ui: &mut Ui, icon: Icon, name: &str) -> bool {
    ui.add(Button::icon_only(icon).name(name)).tooltip(ui, name).clicked
}

/// Only words, which cannot be changed.
pub fn fact(ui: &mut Ui, here: &mut Here, name: &str, value: &str) {
    row(ui, here, name, "", |ui, _| {
        let wide = 0.6 * ui.available_width().max(200.0);
        let text = layout(ui, value, &NAME.max_lines(2), Some(wide));
        let place = ui.allocate(text.size);
        let ink = ui.surface.secondary();
        ui.painter().text(place.min, &text, ink);
        told_text(ui, ("fact", name), place, &format!("{name}: {value}"));
    });
}

/// The way back to the usual, where it is something else.
fn back(ui: &mut Ui, here: &mut Here, setting: &dyn Named) {
    let is_usual = here.desktop.settings.shown(setting).to_string().trim() == setting.usual().to_string().trim();
    if !is_usual {
        let tip = here.say("Back to the usual");
        let button = ui.icon_button(Icon::Undo);
        if alovira::ResponseExt::tooltip(button, ui, &tip).clicked {
            here.act(plumora_look::link::Act::Forget { name: setting.name().into() });
        }
    }
}

pub fn toggle(ui: &mut Ui, name: &str, mut is: bool) -> Option<bool> {
    let accent = ui.ctx.theme.accent;
    ui.add(Toggle::new(name, &mut is).hide_label().tint(accent).scale(0.86)).changed.then_some(is)
}

pub fn switch(ui: &mut Ui, here: &mut Here, name: &'static str, note: &str, setting: &Setting<Switch>) {
    let name = here.say(name);
    let note = if note.is_empty() { String::new() } else { here.say(note) };
    row(ui, here, &name, &note, |ui, here| {
        back(ui, here, setting);
        if let Some(is) = toggle(ui, &name, here.desktop.settings.get(setting)) {
            here.set_switch(setting, is);
        }
    });
}

/// `names` say in English what each of the words means.
pub fn choice<T>(ui: &mut Ui, here: &mut Here, name: &'static str, setting: &Setting<Choice<T>>, names: &[&str])
where
    Choice<T>: Kind<Is = T>,
    T: PartialEq + 'static,
{
    noted_choice(ui, here, name, "", setting, names);
}

/// The same with a note below the name.
pub fn noted_choice<T>(
    ui: &mut Ui,
    here: &mut Here,
    name: &'static str,
    note: &str,
    setting: &Setting<Choice<T>>,
    names: &[&str],
) where
    Choice<T>: Kind<Is = T>,
    T: PartialEq + 'static,
{
    let name = here.say(name);
    let note = if note.is_empty() { String::new() } else { here.say(note) };
    let now = here.desktop.settings.get(setting);
    let mut place = setting.kind.0.iter().position(|(_, one)| *one == now).unwrap_or_default();
    row(ui, here, &name, &note, |ui, here| {
        back(ui, here, setting);
        if one_of(ui, here, &name, &mut place, names) {
            here.set_choice(setting, place);
        }
    });
}

/// A few short ones lie beside each other. Says whether another one was chosen.
pub fn one_of(ui: &mut Ui, here: &Here, name: &str, place: &mut usize, names: &[&str]) -> bool {
    const MOST: usize = 4;
    const HIGH: f32 = 32.0;
    const PADDING: f32 = 14.0;
    const GAP: f32 = 2.0;
    /// Around all of them, which are one thing.
    const AROUND: f32 = 3.0;
    let names: Vec<String> = names.iter().map(|name| here.say(name)).collect();
    let style = TextStyle::new(13.5).weight(Weight::Medium).max_lines(1);
    let texts: Vec<_> = names.iter().map(|name| layout(ui, name, &style, None)).collect();
    let wide = |text: &Vec2| text.x.ceil() + 2.0 * PADDING;
    let all = texts.iter().map(|text| wide(&text.size) + GAP).sum::<f32>() - GAP;
    if names.len() > MOST || all > 0.85 * ui.available_width() {
        return one_of_said(ui, name, place, &names);
    }
    let track = ui.allocate(vec2(all + 2.0 * AROUND, HIGH + 2.0 * AROUND));
    let ground = ui.surface.fill().fade(0.75);
    ui.painter().fill(track, CORNERS, ground);
    let whole = track.shrink(AROUND);
    let mut left = if here.is_mirrored { whole.max.x } else { whole.min.x };
    let before = *place;
    for (number, text) in texts.iter().enumerate() {
        let wide = wide(&text.size);
        left -= if here.is_mirrored { wide } else { 0.0 };
        let area = rect(left, whole.min.y, wide, HIGH);
        left += if here.is_mirrored { -GAP } else { wide + GAP };
        let is_chosen = number == before;
        let response = button(ui, (name, number), area, false);
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(is_chosen)), Motion::SMOOTH);
        let accent = ui.ctx.theme.accent.fade(part);
        ui.painter().fill(area, CORNERS - 2.0, accent);
        let ink = ui.surface.text().lerp(Color::WHITE, part);
        ui.painter().text(area.center() - text.size * 0.5, text, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Radio, area, names[number].as_str()).toggled(is_chosen));
        if response.clicked {
            *place = number;
        }
    }
    *place != before
}

pub fn one_of_said(ui: &mut Ui, name: &str, place: &mut usize, names: &[String]) -> bool {
    if *place < names.len() {
        return ComboBox::new(name, place, names).width(COMBO).show(ui).changed;
    }
    // Nothing is chosen yet, and an empty field would look broken.
    let all: Vec<&str> = ["—"].into_iter().chain(names.iter().map(String::as_str)).collect();
    let mut chosen = 0;
    let is_new = ComboBox::new(name, &mut chosen, &all).width(COMBO).show(ui).changed && chosen > 0;
    if is_new {
        *place = chosen - 1;
    }
    is_new
}

/// Says to what it was moved.
pub fn slider(ui: &mut Ui, name: &str, now: u32, least: u32, most: u32) -> Option<u32> {
    let mut to = now.clamp(least, most);
    ui.add(Slider::new(name, &mut to, least..=most).width(SLIDER)).changed.then_some(to)
}

/// How much something is, beside what changes it. It does not move when there is another number.
pub fn amount(ui: &mut Ui, text: &str) {
    let text = layout(ui, text, &TextStyle::new(13.5).max_lines(1), None);
    let place = ui.allocate(vec2(text.size.x.max(58.0), text.size.y));
    let ink = ui.surface.secondary();
    ui.painter().text(vec2(place.max.x - text.size.x, place.min.y), &text, ink);
}

pub fn percent(now: u32, most: u32) -> String {
    format!("{} %", (100 * u64::from(now) + u64::from(most) / 2) / u64::from(most.max(1)))
}

/// Colors to choose from, each with its name. Says which one was.
pub fn colors(ui: &mut Ui, here: &Here, all: &[(Color, String)], chosen: Option<usize>) -> Option<usize> {
    const SIZE: f32 = 30.0;
    const GAP: f32 = 6.0;
    let whole = ui.allocate(vec2(all.len() as f32 * (SIZE + GAP) - GAP, SIZE));
    let mut wanted = None;
    for (number, (color, name)) in all.iter().enumerate() {
        let from = number as f32 * (SIZE + GAP);
        let left = if here.is_mirrored { whole.max.x - from - SIZE } else { whole.min.x + from };
        let place = rect(left, whole.min.y, SIZE, SIZE);
        let id = ui.name(("color", number));
        let response = ui.interact(id, place, Sense::Click);
        let is_chosen = chosen == Some(number);
        let more = f32::from(u8::from(response.hovered && !is_chosen));
        let more = ui.ctx.animate(id.with("size"), more, Motion::SMOOTH);
        ui.painter().fill(place.shrink(4.0 - 1.5 * more), Corners::Capsule, *color);
        if is_chosen {
            let ink = ui.surface.text();
            ui.painter().stroke(place.shrink(1.0), Corners::Capsule, 2.0, ink);
        }
        ui.focusable(&response);
        ui.focus_ring(id, place, 0.5 * SIZE);
        ui.describe(|| AccessNode::new(id, Role::Radio, place, name.as_str()).toggled(is_chosen));
        if response.tooltip(ui, name).clicked {
            wanted = Some(number);
        }
    }
    wanted
}

/// A number to choose with a slider, and what it counts.
pub fn number(ui: &mut Ui, here: &mut Here, name: &'static str, note: &str, setting: &Setting<Number>, unit: &str) {
    let name = here.say(name);
    let note = if note.is_empty() { String::new() } else { here.say(note) };
    let now = here.desktop.settings.get(setting);
    let (least, most) = (setting.kind.least, setting.kind.most);
    row(ui, here, &name, &note, |ui, here| {
        back(ui, here, setting);
        let mut to = now;
        if ui.add(Slider::new(name.as_str(), &mut to, least..=most).width(SLIDER)).changed && to != now {
            here.set_written(setting.name, to.to_string());
        }
        amount(ui, &format!("{now}{unit}"));
    });
}

/// One of the themes in the folders with icons. `part` is the folder or the file that such a theme has.
pub fn theme(ui: &mut Ui, here: &mut Here, name: &'static str, setting: &Setting<Text>, part: &str, usual: &str) {
    let name = here.say(name);
    let known = here.computer.themes.entry(part.to_string()).or_insert_with(|| themes(part)).clone();
    one_of_names(ui, here, &name, setting, known, usual);
}

/// One of these names, with the usual one in front.
pub fn one_of_names(
    ui: &mut Ui,
    here: &mut Here,
    name: &str,
    setting: &Setting<Text>,
    known: Vec<String>,
    usual: &str,
) {
    let now = here.desktop.settings.get(setting);
    let mut names = vec![usual.to_string()];
    names.extend(known.into_iter().filter(|known| known != usual));
    let mut place = names.iter().position(|name| *name == now).unwrap_or(usize::MAX);
    let mut said = names.clone();
    if usual == "default" {
        said[0] = here.say("That of the system");
    }
    row(ui, here, name, "", |ui, here| {
        back(ui, here, setting);
        if one_of_said(ui, name, &mut place, &said) {
            here.set_text(setting, &names[place]);
        }
    });
}

/// Where a picture is. It says so once somebody wants to use one that is there. `now` is the one that is used.
pub fn file(ui: &mut Ui, here: &mut Here, name: &str, now: &str) -> Option<String> {
    let id = ui.name("path");
    let mut path: String = ui.ctx.get(id);
    if path.is_empty() {
        path = now.to_string();
    }
    let is_there = |path: &str| match path.strip_prefix("~/") {
        Some(rest) => home().join(rest).is_file(),
        None => Path::new(path).is_file(),
    };
    let is_wrong = !path.is_empty() && !is_there(&path);
    let note = if is_wrong { here.say("There is no such file") } else { String::new() };
    let is_wanted = row(ui, here, name, &note, |ui, here| {
        let hint = here.say("Where the picture is, such as /home/me/sea.jpg");
        let field = ui.add(TextField::new(hint.as_str(), &mut path).width(280.0));
        field.submitted(ui) || ui.button(&*here.say("Use")).clicked
    });
    ui.ctx.set(id, path.clone());
    (is_wanted && is_there(&path)).then_some(path)
}

/// Why the last change was not made, if it was not.
pub fn failed(ui: &mut Ui, here: &Here, why: Option<&Why>) {
    let text = match why {
        Some(Why::NotAllowed) => here.say("Nothing was changed, as it was not allowed."),
        Some(Why::Silent(address)) => here.fill(
            "Nothing answers at {address}. The printer may be off, or the address wrong.",
            &[("address", address)],
        ),
        Some(Why::Other(text)) => text.clone(),
        Some(Why::Missing) | None => return,
    };
    ui.add(Banner::warning(text.as_str()));
    ui.space(6.0);
}

/// Something that is not there, and why. The daemon may only not have told of it yet, so this waits a moment.
pub fn missing(ui: &mut Ui, here: &mut Here, text: &str) {
    const WAIT: f64 = 1.0;
    let (id, now) = (ui.name(("missing", text)), ui.ctx.time());
    let since = ui.ctx.get::<Option<f64>>(id).unwrap_or(now);
    ui.ctx.set(id, Some(since));
    if now - since < WAIT {
        return ui.ctx.request_repaint_after(std::time::Duration::from_secs_f64(WAIT + since - now));
    }
    card(ui, here, |ui, here| {
        ui.space(10.0);
        here.note(ui, text);
        ui.space(10.0);
    });
}

/// A button of its own between the cards. Says whether it was clicked.
pub fn press(ui: &mut Ui, here: &Here, name: &str) -> bool {
    at_start(ui, here, name, |ui, place| {
        if let Some(place) = place {
            around(ui, place);
        }
        ui.button(name).clicked
    })
}

/// The same with several beside each other. Says which one was clicked.
pub fn press_one(ui: &mut Ui, here: &Here, names: &[&str]) -> Option<usize> {
    let mut order: Vec<(usize, &str)> = names.iter().copied().enumerate().collect();
    if here.is_mirrored {
        order.reverse();
    }
    at_start(ui, here, &names.join(" "), |ui, place| {
        ui.spacing = APART;
        let mut left = place.map(|place| place.min.x);
        let mut clicked = None;
        for (number, name) in order {
            let id = ui.name(("wide", name));
            let used: Vec2 = ui.ctx.get(id);
            if let (Some(place), Some(left)) = (place, &mut left) {
                around(ui, rect(*left, place.min.y, used.x, used.y));
                *left += used.x + APART;
            }
            let button = ui.button(name);
            ui.ctx.set(id, button.rect.size());
            if button.clicked {
                clicked = Some(number);
            }
        }
        clicked
    })
}

/// Something beside no name, on the side where lines begin. It is told where it was in the last picture.
pub fn at_start<R>(ui: &mut Ui, here: &Here, name: &str, one: impl FnOnce(&mut Ui, Option<Rect>) -> R) -> R {
    let id = ui.name(("start", name));
    let used: Vec2 = ui.ctx.get(id);
    let place = ui.allocate(vec2(ui.available_width(), used.y));
    let left = if here.is_mirrored { place.max.x - used.x } else { place.min.x };
    let area = Rect::from_min_max(vec2(left, place.min.y), place.max + vec2(place.width(), 0.0));
    let before = (used.x > 0.0).then(|| rect(left, place.min.y, used.x, used.y));
    let placed = ui.at(id.with("one"), area, |ui| ui.row(|ui| one(ui, before))).inner;
    if placed.rect.size() != used {
        ui.ctx.set(id, placed.rect.size());
        ui.ctx.request_relayout();
    }
    placed.inner
}
