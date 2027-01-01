//! Draws the panel with the sets of work, in the style of the one on which somebody leaves.

use alovira::{Corners, Icon, Rect, Ui, rect};
use plumora_look::settings::ProgramSet;
use plumora_look::surface::Window;
use plumora_look::{Field, show_picture};

use crate::leave::Does;
use crate::leave_view::{MOST, ROW, Sheet, TEXT, TITLE, WIDE};
use crate::pictures::SET;
use crate::sets::{WORK, about};

const FIELD: f32 = 38.0;
/// Of the panel without its rows.
const REST: f32 = 150.0;

pub fn place(all: Rect, high: f32) -> Rect {
    let wide = WIDE.min(all.width() - 16.0).max(1.0);
    let top = (all.center().y - 0.5 * high).max(all.min.y + 8.0);
    rect((all.center().x - 0.5 * wide).round(), top.round(), wide.round(), high)
}

/// The rows that are seen when there is no room for all, with the marked one among them.
fn seen(count: usize, marked: usize, most: usize) -> std::ops::Range<usize> {
    let most = most.clamp(1, count.max(1));
    let first = marked.saturating_sub(most / 2).min(count.saturating_sub(most));
    first..(first + most).min(count)
}

/// All sets, and below them the way to keep a new one. Says which one was clicked.
pub fn choose(sheet: &mut Sheet, sets: &[ProgramSet], marked: usize, screen: f32) -> Option<usize> {
    let words = &sheet.desktop().words;
    let (ink, quiet) = (sheet.ui().surface.text(), sheet.ui().surface.secondary());
    sheet.text(words.say(WORK), &TITLE, ink, 6.0);
    let text = if sets.is_empty() {
        words.say("Arrange everything as you need it for your work, and keep it. Later one step brings it back.")
    } else {
        words.say("Windows that do not belong to it are closed. You are asked before anything is lost.")
    };
    sheet.text(text, &TEXT, quiet, 14.0);
    let most = ((screen - REST) / ROW).floor().max(2.0) as usize - 1;
    let mut clicked = None;
    for number in seen(sets.len(), marked.min(sets.len().saturating_sub(1)), most) {
        let set = &sets[number];
        let mut note = about(set, sheet.desktop());
        if set.work.is_none() {
            note = words.fill("Only opens {programs}", &[("programs", &note)]);
        }
        if sheet.row(("set", &set.name), (&set.name, &note), marked == number, |ui, at| show_picture(ui, at, SET)) {
            clicked = Some(number);
        }
    }
    let new = (words.say("Keep what is open now"), words.say("Programs, workspaces, wallpaper and do not disturb"));
    let is_new = sheet.row("new", new, marked == sets.len(), |ui, at| {
        let ink = ui.surface.text();
        ui.painter().icon(at.center(), 18.0, Icon::Plus, ink);
    });
    if is_new { Some(sets.len()) } else { clicked }
}

/// Asks for a name.
pub fn name(sheet: &mut Sheet, field: &mut Field) -> Option<Does> {
    let words = &sheet.desktop().words;
    let (ink, quiet) = (sheet.ui().surface.text(), sheet.ui().surface.secondary());
    sheet.text(words.say("Keep what is open now"), &TITLE, ink, 6.0);
    let text = words.say("The programs are kept with their workspaces, the wallpaper, and whether nothing pops up. It takes the place of a set with the same name.");
    sheet.text(text, &TEXT, quiet, 14.0);
    let line = sheet.line(FIELD, 16.0);
    let ui: &mut Ui = sheet.ui();
    let ground = ui.surface.fill();
    ui.painter().fill(line, Corners::Round(12.0), ground);
    field.show(ui, line, words.say("Name, such as Work or Photos"), words.is_from_right());
    sheet.buttons(&[(words.say("Cancel"), Does::Stay), (words.say("Keep"), Does::Anyway)], Some(Does::Anyway))
}

/// How many can be chosen while windows close.
pub fn count(stay: &[&Window]) -> usize {
    if stay.is_empty() { 1 } else { 2 + stay.len().min(MOST) }
}

/// Waits for the windows that do not belong to it. Says what was clicked, or chosen with the keys.
pub fn closes(
    sheet: &mut Sheet,
    set: &ProgramSet,
    stay: &[&Window],
    (marked, is_chosen): (usize, bool),
) -> Option<Does> {
    let words = &sheet.desktop().words;
    let ink = sheet.ui().surface.text();
    let windows = stay.iter().take(MOST).map(|window| Does::Window(window.id));
    let marked = [Does::Stay, Does::Anyway].into_iter().chain(windows).nth(marked);
    let clicked = if stay.is_empty() {
        sheet.text(&set.name, &TITLE, ink, 6.0);
        sheet.text(words.say("The programs are closing…"), &TEXT, ink, 16.0);
        sheet.buttons(&[(words.say("Stay"), Does::Stay)], marked)
    } else {
        sheet.still_open(stay, marked, words.say("Leave them open"))
    };
    clicked.or(marked.filter(|_| is_chosen))
}

#[cfg(test)]
mod tests {
    use super::seen;

    #[test]
    fn the_marked_one_is_always_seen() {
        assert_eq!(seen(3, 2, 8), 0..3);
        assert_eq!(seen(0, 0, 8), 0..0);
        for marked in 0..20 {
            let seen = seen(20, marked, 7);
            assert!(seen.contains(&marked) && seen.len() == 7, "{marked}: {seen:?}");
        }
    }
}
