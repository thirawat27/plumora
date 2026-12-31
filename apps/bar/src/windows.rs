//! The programs and the windows on a bar.

use alovira::{Corners, Id, Motion, Rect, Response, TextStyle, Ui, rect, vec2};
use plumora_look::settings::{BAR_EVERYWHERE, BAR_JOINS, BAR_TITLES, Joins};
use plumora_look::surface::{Screen, Window, WindowId, Wish};
use plumora_look::{Desktop, button, layout, show_picture};

use crate::away::is_seen;
use crate::entries::{Entry, entries, fit};
use crate::programs;
use crate::rail::{BUTTON, Rail};
use crate::teller::Teller;

const BETWEEN: f32 = 4.0;
const ICON: f32 = 30.0;
const TITLE: TextStyle = TextStyle::new(13.5).max_lines(1);
/// The longest title.
const LONGEST: f32 = 150.0;

/// What a bar has room for.
pub struct Row {
    entries: Vec<Entry>,
    /// How much longer each button is for the title of its window.
    titles: Vec<f32>,
}

impl Row {
    pub fn long(&self) -> f32 {
        let count = self.entries.len() as f32;
        count * BUTTON + (count - 1.0).max(0.0) * BETWEEN + self.titles.iter().sum::<f32>()
    }
}

/// The windows that a bar of this screen shows.
fn listed(screen: &Screen, desktop: &Desktop) -> Vec<Window> {
    let everywhere = desktop.settings.get(&BAR_EVERYWHERE);
    // One that calls is shown wherever it is.
    let is_listed = |window: &&Window| everywhere || window.calls || is_seen(window, screen, &desktop.spaces);
    desktop.windows.iter().filter(is_listed).cloned().collect()
}

pub fn row(ui: &mut Ui, screen: &Screen, desktop: &Desktop, room: f32, is_upright: bool) -> Row {
    let windows = listed(screen, desktop);
    let most = ((room + BETWEEN) / (BUTTON + BETWEEN)).max(1.0) as usize;
    let of = |window: &Window| programs::ALL.iter().position(|program| program.owns(&window.program));
    let all = |joined| entries(&windows, programs::ALL.len(), of, joined);
    let mut entries = match desktop.settings.get(&BAR_JOINS) {
        Joins::Always => all(true),
        Joins::Never => all(false),
        Joins::Full => Some(all(false)).filter(|apart| apart.len() <= most).unwrap_or_else(|| all(true)),
    };
    fit(&mut entries, most, windows.iter().find(|window| window.active).map(|window| window.id));
    let mut row = Row { titles: vec![0.0; entries.len()], entries };
    if desktop.settings.get(&BAR_TITLES) && !is_upright {
        let titles = row.entries.iter().map(|entry| match title(entry, &windows) {
            Some(title) => layout(ui, title, &TITLE, Some(LONGEST)).size.x + 14.0,
            None => 0.0,
        });
        let titles: Vec<f32> = titles.collect();
        if row.long() + titles.iter().sum::<f32>() <= room {
            row.titles = titles;
        }
    }
    row
}

/// Of all windows of a button, for its tip.
fn titles(windows: &[Window]) -> String {
    let titles: Vec<&str> = windows.iter().map(|window| window.title.as_str()).filter(|it| !it.is_empty()).collect();
    titles.join("\n")
}

/// Of the window that a button stands for.
fn title<'a>(entry: &Entry, windows: &'a [Window]) -> Option<&'a str> {
    let window = windows.iter().find(|window| entry.windows.first() == Some(&window.id))?;
    Some(if window.title.is_empty() { &window.program } else { &window.title })
}

pub fn show(ui: &mut Ui, teller: &mut Teller, start: f32, row: &Row, desktop: &mut Desktop) {
    let mut left = start;
    for (entry, title) in row.entries.iter().zip(&row.titles) {
        let own: Vec<Window> =
            desktop.windows.iter().filter(|window| entry.windows.contains(&window.id)).cloned().collect();
        let id = ui.name(("program", entry.chosen, &entry.program, entry.windows.first()));
        // What is there makes room when a window comes or goes.
        let at = ui.ctx.animate(id.with("place"), left, Motion::SMOOTH);
        let place = teller.rail.place(at, BUTTON + title);
        let response = show_one(ui, id, place, teller.rail, (entry, &own), desktop);
        teller.tell(ui, &response, place, &titles(&own));
        left += BUTTON + title + BETWEEN;
    }
}

fn show_one(
    ui: &mut Ui,
    id: Id,
    place: Rect,
    rail: Rail,
    (entry, windows): (&Entry, &[Window]),
    desktop: &mut Desktop,
) -> Response {
    let is_active = windows.iter().any(|window| window.active);
    let calls = windows.iter().any(|window| window.calls);
    let light = ui.ctx.animate(id.with("calls"), if calls { 1.0 } else { 0.0 }, Motion::SMOOTH);
    ui.painter().fill(place, 12.0, plumora_look::CALLS.fade(0.24 * light));
    let response = button(ui, id, place, is_active);
    let program = entry.chosen.map(|number| &programs::ALL[number]);
    // The title follows the icon as the language is read.
    let first = if rail.is_mirrored { place.max.x - BUTTON } else { place.min.x };
    let icon = rect(first + (BUTTON - ICON) / 2.0, place.min.y + (BUTTON - ICON) / 2.0, ICON, ICON);
    show_picture(ui, icon, program.map_or(programs::OTHER, |program| program.picture));
    let rest = place.width() - BUTTON;
    if rest > 0.0
        && let Some(title) = title(entry, windows)
    {
        let color = ui.surface.text();
        let text = layout(ui, title, &TITLE, Some(rest - 10.0));
        let top = (place.center().y - text.size.y / 2.0).round();
        let left = if rail.is_mirrored { first - text.size.x } else { first + BUTTON };
        ui.painter().text(vec2(left, top), &text, color);
    }
    show_marks(ui, id, place, rail.is_upright, windows);
    if response.clicked {
        match (next(windows), program) {
            (Some((window, wish)), _) => desktop.wish(window, wish),
            (None, Some(program)) => program.start(),
            (None, None) => {}
        }
    }
    response
}

/// A line below the window that is used, and a dot for each other one.
fn show_marks(ui: &mut Ui, id: Id, place: Rect, is_upright: bool, windows: &[Window]) {
    const MOST: usize = 3;
    const APART: f32 = 3.0;
    let long: Vec<f32> = windows.iter().take(MOST).map(|it| if it.active || it.calls { 18.0 } else { 5.0 }).collect();
    let long: Vec<f32> = long
        .iter()
        .enumerate()
        .map(|(index, long)| ui.ctx.animate(id.with(("mark", index)), *long, Motion::SMOOTH))
        .collect();
    let mut at = -(long.iter().sum::<f32>() + APART * long.len().saturating_sub(1) as f32) / 2.0;
    for (window, long) in windows.iter().zip(long) {
        let color = match window {
            Window { active: true, .. } => ui.ctx.theme.accent,
            Window { calls: true, .. } => plumora_look::CALLS,
            Window { hidden: true, .. } => ui.surface.separator(),
            _ => ui.surface.secondary(),
        };
        let mark = if is_upright {
            rect(place.min.x + 1.0, place.center().y + at, 3.5, long)
        } else {
            rect(place.center().x + at, place.max.y - 4.5, long, 3.5)
        };
        ui.painter().fill(mark, Corners::Capsule, color);
        at += long + APART;
    }
}

/// What a click does: one window comes and goes, and of several one comes after the other.
fn next(windows: &[Window]) -> Option<(WindowId, Wish)> {
    let calls = windows.iter().find(|window| window.calls);
    if let Some(window) = calls {
        return Some((window.id, Wish::Use));
    }
    match (windows, windows.iter().position(|window| window.active)) {
        ([], _) => None,
        ([one], Some(_)) => Some((one.id, Wish::Hide)),
        (all, Some(used)) => Some((all[(used + 1) % all.len()].id, Wish::Use)),
        // Those that were put away come last.
        (all, None) => all.iter().rev().max_by_key(|window| !window.hidden).map(|window| (window.id, Wish::Use)),
    }
}

/// Puts all windows away that this screen shows. If there are none, those that were put away last come back.
pub fn show_desktop(screen: &Screen, desktop: &mut Desktop, away: &mut Vec<WindowId>) {
    let is_there = |window: &&Window| !window.hidden && is_seen(window, screen, &desktop.spaces);
    let there: Vec<WindowId> = desktop.windows.iter().filter(is_there).map(|window| window.id).collect();
    if there.is_empty() {
        for window in away.drain(..) {
            desktop.wish(window, Wish::Show);
        }
        return;
    }
    for window in &there {
        desktop.wish(*window, Wish::Hide);
    }
    *away = there;
}

#[cfg(test)]
mod tests {
    use plumora_look::surface::{Window, WindowId, Wish};

    use super::next;

    #[test]
    fn a_click_brings_the_next_window() {
        let window = |number| Window { id: WindowId(number), ..Window::default() };
        assert_eq!(next(&[]), None);
        let (one, two) = (window(1), window(2));
        assert_eq!(next(std::slice::from_ref(&one)), Some((one.id, Wish::Use)));
        let used = Window { active: true, ..window(1) };
        assert_eq!(next(std::slice::from_ref(&used)), Some((one.id, Wish::Hide)));
        assert_eq!(next(&[used.clone(), two.clone()]), Some((two.id, Wish::Use)));
        assert_eq!(next(&[two.clone(), used.clone()]), Some((two.id, Wish::Use)));
        let calls = Window { calls: true, ..window(3) };
        assert_eq!(next(&[used, two.clone(), calls.clone()]), Some((calls.id, Wish::Use)));
        let away = Window { hidden: true, ..window(4) };
        assert_eq!(next(&[away.clone(), two.clone()]), Some((two.id, Wish::Use)));
        assert_eq!(next(std::slice::from_ref(&away)), Some((away.id, Wish::Use)));
    }
}
