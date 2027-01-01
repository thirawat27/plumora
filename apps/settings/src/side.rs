//! The list of the pages, and what was looked for.

use alovira::access::{AccessNode, Role};
use alovira::{Motion, Scroll, TextField, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::{Desktop, around, button, layout, rolls, show_picture};

use crate::find::find;
use crate::pages::PAGES;

/// The field for that.
const SEARCH: f32 = 36.0;
const HIGH: f32 = 34.0;
const HIGH_FOUND: f32 = 48.0;
const HIGH_GROUP: f32 = 26.0;
const BETWEEN: f32 = 2.0;
const ICON: f32 = 22.0;
const NAME: TextStyle = TextStyle::new(14.0).max_lines(1);
const GROUP: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold).max_lines(1);

#[derive(Default)]
pub struct Side {
    wanted: String,
    /// The list was drawn before, so that it can scroll.
    is_drawn: bool,
    /// The open page to which it has scrolled.
    shown: Option<usize>,
}

/// Free at the sides of the list, on its ground.
const BESIDE: f32 = 10.0;

/// Which page to open, and which row on it is looked for.
type Chosen = Option<(usize, Option<&'static str>)>;

pub fn show(ui: &mut Ui, side: &mut Side, open: usize, desktop: &Desktop) -> Chosen {
    let wide = ui.available_width();
    let hint = desktop.words.say("Find a setting");
    let place = ui.cursor();
    around(ui, rect(place.x, place.y, wide, SEARCH));
    ui.add(TextField::new(hint, &mut side.wanted).search().width(wide));
    ui.space(4.0);
    let place = ui.cursor();
    let (area, scroll) = rolls(rect(place.x, place.y, wide, ui.available_height()), BESIDE);
    let name = ui.name("pages");
    ui.at(name, area, |ui| pages(ui, side, open, &scroll, desktop)).inner
}

fn pages(ui: &mut Ui, side: &mut Side, open: usize, scroll: &Scroll, desktop: &Desktop) -> Chosen {
    ui.spacing = BETWEEN;
    let mut chosen = None;
    // It may have been opened from elsewhere.
    if side.wanted.trim().is_empty() && side.shown != Some(open) {
        if side.is_drawn {
            side.shown = Some(open);
            let (now, view) = (scroll.offset(ui), ui.available_height());
            scroll.scroll_to(ui, vec2(now.x, seen(place_of(open), now.y, view)));
        } else {
            side.is_drawn = true;
            ui.ctx.request_repaint();
        }
    }
    scroll.clone().show(ui, |ui| {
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

/// Where the entry of a page begins and ends in the list.
fn place_of(page: usize) -> (f32, f32) {
    let groups = 1 + PAGES[..=page].windows(2).filter(|two| two[0].group != two[1].group).count();
    let top = groups as f32 * (HIGH_GROUP + BETWEEN) + page as f32 * (HIGH + BETWEEN);
    (top, top + HIGH)
}

/// How far to scroll so that it is seen, with a bit of what is around it. No farther than needed.
fn seen((top, bottom): (f32, f32), now: f32, view: f32) -> f32 {
    now.max(bottom + HIGH - view).min((top - HIGH).max(0.0))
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
    let place = ui.allocate(vec2(ui.available_width(), HIGH_GROUP));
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

#[cfg(test)]
mod tests {
    use super::{BETWEEN, HIGH, HIGH_GROUP, place_of, seen};

    #[test]
    fn the_open_page_is_seen_in_the_list() {
        assert_eq!(place_of(0).0, HIGH_GROUP + BETWEEN);
        // The fifth is the first of the next group.
        assert_eq!(place_of(4).0, 2.0 * (HIGH_GROUP + BETWEEN) + 4.0 * (HIGH + BETWEEN));
        assert_eq!((seen((100.0, 134.0), 0.0, 500.0), seen((100.0, 134.0), 300.0, 500.0)), (0.0, 66.0));
        assert_eq!(seen((700.0, 734.0), 0.0, 500.0), 268.0);
    }
}
