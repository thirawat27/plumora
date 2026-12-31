//! The list of the pages, and what was looked for.

use alovira::access::{AccessNode, Role};
use alovira::{Motion, Scroll, TextField, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{Desktop, button, layout, show_picture};

use crate::find::find;
use crate::pages::PAGES;
use crate::rows::around;

/// The field for that.
const SEARCH: f32 = 36.0;
const HIGH: f32 = 34.0;
const HIGH_FOUND: f32 = 48.0;
const ICON: f32 = 22.0;
const NAME: TextStyle = TextStyle::new(14.0).max_lines(1);
const GROUP: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);

#[derive(Default)]
pub struct Side {
    wanted: String,
}

/// Which page to open, and which row on it is looked for.
type Chosen = Option<(usize, Option<&'static str>)>;

pub fn show(ui: &mut Ui, side: &mut Side, open: usize, desktop: &Desktop) -> Chosen {
    let wide = ui.available_width();
    let hint = desktop.words.say("Find a setting");
    let place = ui.cursor();
    around(ui, rect(place.x, place.y, wide, SEARCH));
    ui.add(TextField::new(hint, &mut side.wanted).search().width(wide));
    ui.space(4.0);
    ui.spacing = 2.0;
    let mut chosen = None;
    Scroll::vertical().show(ui, |ui| {
        if side.wanted.trim().is_empty() {
            chosen = all(ui, open, desktop);
            return;
        }
        let found = find(&side.wanted, &desktop.words);
        if found.is_empty() {
            line(ui, desktop.words.say("Nothing found"), desktop);
        }
        for (page, row) in found {
            let title = desktop.words.say(PAGES[page].title);
            let texts = row.map_or(vec![title], |row| vec![desktop.words.say(row), title]);
            if entry(ui, (page, row), page, &texts, false, desktop) {
                chosen = Some((page, row));
            }
        }
    });
    chosen
}

fn all(ui: &mut Ui, open: usize, desktop: &Desktop) -> Chosen {
    let mut chosen = None;
    let mut group = "";
    for (number, page) in PAGES.iter().enumerate() {
        if page.group != group {
            group = page.group;
            line(ui, desktop.words.say(group), desktop);
        }
        if entry(ui, page.name, number, &[desktop.words.say(page.title)], number == open, desktop) {
            chosen = Some((number, None));
        }
    }
    chosen
}

fn line(ui: &mut Ui, text: &str, desktop: &Desktop) {
    let text = layout(ui, text, &GROUP, Some(ui.available_width() - 20.0));
    let place = ui.allocate(vec2(ui.available_width(), 26.0));
    let left = if desktop.words.is_from_right() { place.max.x - 10.0 - text.size.x } else { place.min.x + 10.0 };
    let ink = ui.surface.secondary();
    ui.painter().text(vec2(left, place.max.y - 4.0 - text.size.y), &text, ink);
}

/// Says whether it was clicked. The second text is smaller.
fn entry(
    ui: &mut Ui,
    name: impl std::hash::Hash,
    page: usize,
    texts: &[&str],
    is_open: bool,
    desktop: &Desktop,
) -> bool {
    let high = if texts.len() > 1 { HIGH_FOUND } else { HIGH };
    let place = ui.allocate(vec2(ui.available_width(), high));
    let response = button(ui, name, place, false);
    let dark = ui.ctx.theme.dark;
    let light = ui.ctx.animate(response.id.with("open"), f32::from(u8::from(is_open)), Motion::SMOOTH);
    let accent = ui.ctx.theme.accent.fade(light * if dark { 0.55 } else { 0.13 });
    ui.painter().fill(place, 10.0, accent);
    ui.describe(|| AccessNode::new(response.id, Role::Tab, place, texts[0]).toggled(is_open));
    let is_mirrored = desktop.words.is_from_right();
    let icon = if is_mirrored { place.max.x - 10.0 - ICON } else { place.min.x + 10.0 };
    show_picture(ui, rect(icon, place.center().y - 0.5 * ICON, ICON, ICON), PAGES[page].icon);
    let room = place.width() - ICON - 32.0;
    let ink = [ui.surface.text(), ui.surface.secondary()];
    let styles = [NAME, GROUP];
    let laid: Vec<_> = texts.iter().zip(&styles).map(|(text, style)| layout(ui, text, style, Some(room))).collect();
    let mut top = place.center().y - 0.5 * laid.iter().map(|text| text.size.y).sum::<f32>();
    for (text, ink) in laid.iter().zip(ink) {
        let left = if is_mirrored { icon - 10.0 - text.size.x } else { icon + ICON + 10.0 };
        ui.painter().text(vec2(left, top), text, ink);
        top += text.size.y;
    }
    response.clicked
}
