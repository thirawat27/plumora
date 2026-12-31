//! The rows of a page: a name, and at the other end what changes it.

use alovira::{ComboBox, Corners, Icon, Motion, Rect, Slider, TextStyle, Toggle, Ui, Vec2, Widgets, rect, vec2};
use plumora_look::layout;
use plumora_look::settings::{Choice, Kind, Named, Setting, Switch};

use crate::here::Here;

const HIGH: f32 = 46.0;
const HIGH_WITH_NOTE: f32 = 58.0;
const NAME: TextStyle = TextStyle::new(15.0);
const NOTE: TextStyle = TextStyle::new(12.5);
const COMBO: f32 = 190.0;
const SLIDER: f32 = 220.0;

/// Rows that belong together.
pub fn card(ui: &mut Ui, here: &mut Here, rows: impl FnOnce(&mut Ui, &mut Here)) {
    here.is_first = true;
    ui.card(|ui| rows(ui, here));
    ui.space(6.0);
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
        let line = rect(place.min.x, place.min.y - 0.5 * ui.ctx.theme.spacing, place.width(), 1.0);
        let color = ui.surface.separator();
        ui.painter().fill(line, 0.0, color);
    }
    let is_marked = here.mark.is_some_and(|mark| here.desktop.words.say(mark) == name);
    let light = ui.ctx.animate(id.with("mark"), if is_marked { 0.14 } else { 0.0 }, Motion::SMOOTH);
    if light > 0.001 {
        let color = ui.ctx.theme.accent.fade(light);
        ui.painter().fill(place.expand(6.0), Corners::Round(12.0), color);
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
    let described = ui.ctx.described();
    let placed = ui.at(id.with("controls"), area, |ui| ui.row(|ui| controls(ui, here)));
    ui.ctx.name_described(described, name);
    let size = placed.inner.rect.size();
    if (size.x - used.x).abs() > 0.5 || (size.y - used.y).abs() > 0.5 {
        ui.ctx.set(id, size);
        ui.ctx.request_relayout();
    }
    placed.inner.inner
}

/// Only words, which cannot be changed.
pub fn fact(ui: &mut Ui, here: &mut Here, name: &str, value: &str) {
    row(ui, here, name, "", |ui, _| {
        let wide = 0.6 * ui.available_width().max(200.0);
        let text = layout(ui, value, &NAME.max_lines(2), Some(wide));
        let place = ui.allocate(text.size);
        let ink = ui.surface.secondary();
        ui.painter().text(place.min, &text, ink);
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
    ui.add(Toggle::new(name, &mut is).hide_label()).changed.then_some(is)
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
    let name = here.say(name);
    let now = here.desktop.settings.get(setting);
    let mut place = setting.kind.0.iter().position(|(_, one)| *one == now).unwrap_or_default();
    row(ui, here, &name, "", |ui, here| {
        back(ui, here, setting);
        if one_of(ui, here, &name, &mut place, names) {
            here.set_choice(setting, place);
        }
    });
}

/// Says whether another one was chosen.
pub fn one_of(ui: &mut Ui, here: &Here, name: &str, place: &mut usize, names: &[&str]) -> bool {
    let names: Vec<String> = names.iter().map(|name| here.say(name)).collect();
    one_of_said(ui, name, place, &names)
}

pub fn one_of_said(ui: &mut Ui, name: &str, place: &mut usize, names: &[String]) -> bool {
    ComboBox::new(name, place, names).width(COMBO).show(ui).changed
}

/// Says to what it was moved.
pub fn slider(ui: &mut Ui, name: &str, now: u32, least: u32, most: u32) -> Option<u32> {
    let mut to = now.clamp(least, most);
    ui.add(Slider::new(name, &mut to, least..=most).width(SLIDER)).changed.then_some(to)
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
    card(ui, here, |ui, here| here.note(ui, text));
}

/// A button of its own between the cards. Says whether it was clicked.
pub fn press(ui: &mut Ui, here: &Here, name: &str) -> bool {
    let id = ui.name(("press", name));
    let used: Vec2 = ui.ctx.get(id);
    let place = ui.allocate(vec2(ui.available_width(), used.y));
    let left = if here.is_mirrored { place.max.x - used.x } else { place.min.x };
    let area = Rect::from_min_max(vec2(left, place.min.y), place.max + vec2(place.width(), 0.0));
    let placed = ui.at(id.with("button"), area, |ui| ui.row(|ui| ui.button(name).clicked)).inner;
    if placed.rect.size() != used {
        ui.ctx.set(id, placed.rect.size());
        ui.ctx.request_relayout();
    }
    placed.inner
}
