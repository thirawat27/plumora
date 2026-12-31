//! The programs and the windows on a bar.

use alovira::{Corners, Id, Motion, Rect, Response, Spring, TextStyle, Ui, rect, vec2};
use plumora_look::link::Badge;
use plumora_look::programs::Start;
use plumora_look::settings::{BAR_EVERYWHERE, BAR_JOINS, BAR_TITLES, Joins};
use plumora_look::surface::{Screen, Window, WindowId, Wish};
use plumora_look::{Desktop, Small, button, layout, show_icon, start};

use crate::away::is_seen;
use crate::badges;
use crate::entries::{Entry, entries, fit};
use crate::order::{Order, Pulled};
use crate::programs;
use crate::rail::{BUTTON, Rail};
use crate::status::{Status, about_level};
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

pub fn row(ui: &mut Ui, order: &mut Order, screen: &Screen, desktop: &Desktop, (room, is_upright): (f32, bool)) -> Row {
    let windows = listed(screen, desktop);
    let most = ((room + BETWEEN) / (BUTTON + BETWEEN)).max(1.0) as usize;
    let (chosen, of) =
        (order.sort_chosen(programs::chosen(desktop)), |window: &Window| (window.id, programs::of(window, desktop)));
    let mut named: Vec<(WindowId, String)> = windows.iter().map(of).collect();
    order.sort_others(&mut named);
    let all = |joined| entries(&named, &chosen, joined);
    let mut entries = match desktop.settings.get(&BAR_JOINS) {
        Joins::Always => all(true),
        Joins::Never => all(false),
        Joins::Full => Some(all(false)).filter(|apart| apart.len() <= most).unwrap_or_else(|| all(true)),
    };
    fit(&mut entries, most, windows.iter().find(|window| window.active).map(|window| window.id));
    let mut row = Row { titles: vec![0.0; entries.len()], entries };
    if desktop.settings.get(&BAR_TITLES) && !is_upright {
        let titles = row.entries.iter().map(|entry| match title(entry, &windows, desktop) {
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

/// The titles of all windows of a button, or the name of its program: what its tip says.
fn told(entry: &Entry, windows: &[Window], desktop: &Desktop) -> String {
    if windows.is_empty() {
        return programs::installed(&entry.program, desktop).map(|program| program.name.clone()).unwrap_or_default();
    }
    let titles: Vec<&str> = windows.iter().map(|window| window.title.as_str()).filter(|it| !it.is_empty()).collect();
    titles.join("\n")
}

/// The windows as the button shows them small.
fn small(windows: &[Window]) -> Vec<Small> {
    let small = |window: &Window| Small {
        id: window.id,
        title: window.title.clone(),
        program: window.program.clone(),
        active: window.active,
    };
    windows.iter().map(small).collect()
}

/// Of the window that a button stands for.
fn title<'a>(entry: &Entry, windows: &'a [Window], desktop: &'a Desktop) -> Option<&'a str> {
    let window = windows.iter().find(|window| entry.windows.first() == Some(&window.id))?;
    let name = programs::installed(&entry.program, desktop).map_or(&window.program, |program| &program.name);
    Some(if window.title.is_empty() { name } else { &window.title })
}

/// Says for which button and where somebody wants the menu.
pub fn show<'a>(
    ui: &mut Ui,
    (teller, order): (&mut Teller, &mut Order),
    from: f32,
    (row, badges, status): (&'a Row, &[Badge], &mut Status),
    desktop: &mut Desktop,
) -> Option<(&'a Entry, Rect)> {
    let (mut left, mut wanted) = (from, None);
    let mut middles: Vec<(&Entry, f32)> = Vec::new();
    let mut buttons: Vec<(Id, &Entry, f32, f32)> = Vec::new();
    for (entry, title) in row.entries.iter().zip(&row.titles) {
        middles.push((entry, left + (BUTTON + title) / 2.0));
        buttons.push((ui.name(("program", &entry.program, entry.windows.first())), entry, left, *title));
        left += BUTTON + title + BETWEEN;
    }
    // What is pulled lies above the others.
    buttons.sort_by_key(|(id, ..)| order.place(*id).is_some());
    for (id, entry, left, title) in buttons {
        let own: Vec<Window> =
            desktop.windows.iter().filter(|window| entry.windows.contains(&window.id)).cloned().collect();
        // What is there makes room when a window comes or goes, or when another button is pulled there.
        let at = match order.place(id) {
            Some(at) => {
                // It goes on from here when it is let go.
                ui.ctx.set(id.with("place"), Spring::new(at));
                at
            }
            None => ui.ctx.animate(id.with("place"), left, Motion::SMOOTH),
        };
        let place = teller.rail.place(at, BUTTON + title);
        let response = show_one(ui, id, (place, title), teller.rail, (entry, &own), desktop);
        // Only the first button of a program has it.
        let first = row.entries.iter().find(|other| other.program == entry.program);
        if let Some(badge) = badges::of(&entry.program, badges, desktop).filter(|_| first == Some(entry)) {
            badges::show(ui, icon_of(place, teller.rail), badge, teller.rail.is_mirrored);
        }
        let pointer = response.pointer.map_or(at, |pointer| teller.rail.along(pointer));
        match order.follow((id, &response), (entry, at), pointer, &middles) {
            Pulled::No if response.clicked => click(entry, &own, desktop),
            Pulled::No => {}
            Pulled::Now => ui.ctx.request_repaint(),
            Pulled::LetGo(changed) => {
                if let Some(after) = changed {
                    let before = programs::chosen(desktop);
                    programs::arrange(&after, desktop);
                    order.change(before, after);
                }
                ui.ctx.request_repaint();
            }
        }
        if response.hovered {
            status.wheel.turn_program(ui.ctx.input.scroll.y, &entry.program, &mut status.sound, desktop);
        }
        match status.wheel.told(&entry.program, &status.sound, desktop).filter(|_| response.hovered) {
            Some((level, rest)) => {
                ui.ctx.request_repaint_after(rest);
                let text = format!("{} · {}", desktop.words.say("Sound"), about_level(level, &desktop.words));
                teller.tell(ui, &response, place, &text);
            }
            None => teller.tell_windows(ui, &response, place, (&told(entry, &own, desktop), &small(&own))),
        }
        if response.secondary_clicked {
            wanted = Some((entry, place));
        }
    }
    wanted
}

fn show_one(
    ui: &mut Ui,
    id: Id,
    (place, long): (Rect, f32),
    rail: Rail,
    (entry, windows): (&Entry, &[Window]),
    desktop: &Desktop,
) -> Response {
    let is_active = windows.iter().any(|window| window.active);
    let calls = windows.iter().any(|window| window.calls);
    let light = ui.ctx.animate(id.with("calls"), if calls { 1.0 } else { 0.0 }, Motion::SMOOTH);
    ui.painter().fill(place, 12.0, plumora_look::CALLS.fade(0.24 * light));
    let response = button(ui, id, place, is_active);
    // The title follows the icon as the language is read.
    let first = if rail.is_mirrored { place.max.x - BUTTON } else { place.min.x };
    let icon = icon_of(place, rail);
    let pixels = (ICON * ui.ctx.pixels_per_point()).round() as u32;
    let picture = match programs::installed(&entry.program, desktop) {
        Some(program) => desktop.programs.icon(program, pixels),
        None => desktop.programs.icon_of_window(&entry.program, pixels),
    };
    show_icon(ui, icon, &picture);
    if long > 0.0
        && let Some(title) = title(entry, windows, desktop)
    {
        let color = ui.surface.text();
        let text = layout(ui, title, &TITLE, Some(long - 10.0));
        let top = (place.center().y - text.size.y / 2.0).round();
        let left = if rail.is_mirrored { first - text.size.x } else { first + BUTTON };
        ui.painter().text(vec2(left, top), &text, color);
    }
    show_marks(ui, id, place, rail.is_upright, windows);
    response
}

/// Where the icon of a button is.
fn icon_of(place: Rect, rail: Rail) -> Rect {
    let first = if rail.is_mirrored { place.max.x - BUTTON } else { place.min.x };
    rect(first + (BUTTON - ICON) / 2.0, place.min.y + (BUTTON - ICON) / 2.0, ICON, ICON)
}

fn click(entry: &Entry, windows: &[Window], desktop: &mut Desktop) {
    match (next(windows), programs::installed(&entry.program, desktop)) {
        (Some((window, wish)), _) => desktop.wish(window, wish),
        (None, Some(program)) => start(program, &Start::default()),
        (None, None) => {}
    }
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
