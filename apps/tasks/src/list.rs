//! The list with its columns.

use alovira::access::{AccessNode, Role};
use alovira::{Icon, Sense, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_busy::{State, is_runner, percent};
use plumora_files::shown;
use plumora_look::words::{Words, to_say};
use plumora_look::{Desktop, Icon as Drawing, PROGRAM, Picture, button, picture, rolls, show_icon};

use crate::columns::Column;
use crate::lay::{Lay, write, write_end};
use crate::rows::{Key, Row, Sign, Step, long};

pub const HIGH: f32 = 46.0;
pub const HEAD: f32 = 30.0;
const ICON: f32 = 28.0;
const PADDING: f32 = 12.0;
/// Free at the sides of the lists, up to the edges of the window.
pub const BESIDE: f32 = 18.0;
const DESKTOP: Picture = picture!("icons", "display");
const SYSTEM: Picture = picture!("icons", "computer");
const TERMINAL: Picture = picture!("icons", "terminal");
/// Something without a window.
const BEHIND: Picture = picture!("icons", "machine");
const TITLE: TextStyle = TextStyle::new(12.5).weight(Weight::Semibold);
const NAME: TextStyle = TextStyle::new(14.0);
const NOTE: TextStyle = TextStyle::new(12.0);
const VALUE: TextStyle = TextStyle::new(13.5);
/// How far each step of a tree goes in, and the room for the arrow that folds it.
const STEP: f32 = 16.0;
const ARROW: f32 = 20.0;

/// Those that are shown, with their widths.
pub type Columns = [(Column, f32)];

/// What somebody wants with the names of the columns.
pub enum Head {
    Sort(Column),
    /// The menu of the columns, at this place.
    Menu(Vec2),
}

/// What somebody wants with a row.
pub enum Did {
    Choose(Key),
    Open(Key),
    Menu(Key, Vec2),
    Turn(Key),
}

#[derive(Default)]
pub struct Seen {
    pub did: Option<Did>,
    /// The one that has the keyboard.
    pub focused: Option<Key>,
    /// The middle of the one that is chosen, if it can be seen.
    pub chosen_at: Option<Vec2>,
}

/// What the numbers are called when they are added up.
fn name_of(column: Column, is_sum: bool) -> &'static str {
    match column {
        Column::Disk if is_sum => to_say("Disk in all"),
        Column::Memory if is_sum => to_say("Most memory"),
        Column::Processor if is_sum => to_say("Processor time"),
        _ => column.name(),
    }
}

/// Where the names are, and then each column.
fn places(line: Lay, columns: &Columns) -> (Lay, Vec<(Column, Lay)>) {
    let mut from = (line.wide() - columns.iter().map(|(_, wide)| wide).sum::<f32>()).max(0.0);
    let names = line.part(0.0, from);
    let all = columns.iter().map(|(column, wide)| {
        from += wide;
        (*column, line.part(from - wide, from))
    });
    (names, all.collect())
}

/// What somebody wants now, if a name was clicked.
pub fn head(
    ui: &mut Ui,
    line: Lay,
    columns: &Columns,
    (order, is_turned, is_sum): (Column, bool, bool),
    words: &Words,
) -> Option<Head> {
    let (names, all) = places(line, columns);
    let mut wanted = None;
    for (is, place) in [(Column::Name, names)].into_iter().chain(all) {
        let name = words.say(name_of(is, is_sum));
        let response = button(ui, ("order", name), place.area.expand2(vec2(0.0, -2.0)), false);
        let ink = if order == is { ui.surface.text() } else { ui.surface.secondary() };
        // The numbers end where the name of their column ends.
        let inner = place.without(8.0);
        let room = inner.part(0.0, inner.wide() - 18.0);
        let used = if is.is_text() {
            write(ui, room, name, &TITLE, ink)
        } else {
            write_end(ui, inner.part(18.0, inner.wide()), name, &TITLE, ink)
        };
        if order == is {
            // What is written begins with A, and numbers with the most.
            let icon = if is_turned == is.is_text() { Icon::ChevronDown } else { Icon::ChevronUp };
            let sign = if is.is_text() { inner.part(used, used + 18.0) } else { inner.at_end(used, used + 18.0) };
            ui.painter().icon(sign.area.center(), 12.0, icon, ink);
        }
        ui.describe(|| AccessNode::new(response.id, Role::Button, place.area, name).toggled(order == is));
        if response.clicked {
            wanted = Some(Head::Sort(is));
        } else if response.secondary_clicked {
            wanted = Some(Head::Menu(response.pointer.unwrap_or(place.area.center())));
        }
    }
    wanted
}

/// `shows` is the one to which the keys have gone.
pub fn show(
    ui: &mut Ui,
    rows: &[Row],
    columns: &Columns,
    (chosen, shows): (Option<&Key>, Option<&Key>),
    desktop: &Desktop,
) -> Seen {
    let mut seen = Seen::default();
    ui.spacing = 0.0;
    let name = ui.name("rows");
    let (area, scroll) = rolls(ui.area(), BESIDE);
    ui.at(name, area, |ui| {
        ui.spacing = 0.0;
        if let Some(at) = shows.and_then(|shows| rows.iter().position(|row| row.key == *shows)) {
            let (now, top) = (scroll.offset(ui).y, at as f32 * HIGH);
            let to = now.min(top - 8.0).max(top + HIGH + 8.0 - area.height());
            if to != now {
                scroll.scroll_to(ui, vec2(0.0, to));
            }
        }
        scroll.show_rows(ui, HIGH, rows.len(), |ui, some| {
            for row in rows.get(some).unwrap_or_default() {
                let marks = (chosen == Some(&row.key), shows == Some(&row.key));
                line(ui, row, columns, marks, &mut seen, desktop);
            }
        });
    });
    seen
}

pub const fn state_name(state: State) -> &'static str {
    match state {
        State::Works => to_say("Works"),
        State::Waits => to_say("Waits"),
        State::Stuck => to_say("Waits for a disk"),
        State::Paused => to_say("Paused"),
    }
}

pub const fn rank_name(nice: i32) -> &'static str {
    match nice {
        ..0 => to_say("Higher"),
        0 => to_say("Normal"),
        1..=7 => to_say("A bit lower"),
        _ => to_say("Lower"),
    }
}

fn text_of(row: &Row, column: Column, words: &Words) -> String {
    let need = &row.need;
    let moved = |bytes: u64| match (bytes, row.spent) {
        (0, _) => "–".into(),
        (_, Some(_)) => shown(bytes),
        (_, None) => words.fill("{size}/s", &[("size", &shown(bytes))]),
    };
    match (column, &row.more) {
        (Column::Name, _) => row.name.clone(),
        (Column::Processor, _) => row.spent.map_or_else(|| percent(need.processor), |spent| long(spent, words)),
        (Column::Memory, _) => shown(need.memory),
        (Column::Disk, _) => moved(need.disk.0 + need.disk.1),
        (Column::Read, _) => moved(need.disk.0),
        (Column::Written, _) => moved(need.disk.1),
        (_, None) => String::new(),
        (Column::Share, Some(more)) => percent(more.share),
        (Column::Id, Some(more)) => more.id.to_string(),
        (Column::User, Some(more)) => more.user.clone(),
        (Column::State, Some(more)) => words.say(state_name(more.state)).into(),
        (Column::Rank, Some(more)) => words.say(rank_name(more.nice)).into(),
        (Column::Threads, Some(more)) => more.threads.to_string(),
        (Column::Time, Some(more)) => long(more.worked, words),
        (Column::Command, Some(more)) => more.command.clone(),
    }
}

/// What stands below the name. Nothing is there twice.
fn note(row: &Row, columns: &Columns) -> String {
    let Some(more) = &row.more else { return row.note.clone() };
    let has = |column| columns.iter().any(|(is, _)| *is == column);
    let id = if has(Column::Id) { String::new() } else { more.id.to_string() };
    let command = if has(Column::Command) { "" } else { &more.command };
    [id.as_str(), command].into_iter().filter(|it| !it.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Only programs with a window have an icon of their own.
pub fn drawing(row: &Row, pixels: u32, desktop: &Desktop) -> Drawing {
    let name = match &row.sign {
        Sign::Desktop => return Drawing::Drawing(DESKTOP),
        Sign::System => return Drawing::Drawing(SYSTEM),
        Sign::Named(name) => name,
    };
    match desktop.programs.icon_called(name, pixels) {
        Drawing::Drawing(PROGRAM) if is_runner(name) => Drawing::Drawing(TERMINAL),
        Drawing::Drawing(PROGRAM) if !matches!(row.key, Key::Program(_)) => Drawing::Drawing(BEHIND),
        found => found,
    }
}

fn line(
    ui: &mut Ui,
    row: &Row,
    columns: &Columns,
    (is_chosen, is_shown): (bool, bool),
    seen: &mut Seen,
    desktop: &Desktop,
) {
    let words = &desktop.words;
    let whole = Lay::new(ui.allocate(vec2(ui.available_width(), HIGH)), words.is_from_right());
    let place = whole.with(whole.area.expand2(vec2(0.0, -1.0)));
    if is_chosen {
        let color = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.45 } else { 0.14 });
        ui.painter().fill(place.area, 10.0, color);
        seen.chosen_at = Some(place.area.center());
    }
    let response = button(ui, &row.key, place.area, false);
    if is_shown {
        ui.ctx.move_focus_to(response.id);
    }
    if response.focused || is_shown {
        seen.focused = Some(row.key.clone());
    }
    let (ink, faint) = (ui.surface.text(), ui.surface.secondary());
    let (names, cells) = places(place, columns);
    for (column, cell) in cells {
        let (text, inner) = (text_of(row, column, words), cell.without(8.0));
        if column.is_text() {
            write(ui, inner, &text, &VALUE, faint);
        } else {
            write_end(ui, inner, &text, &VALUE, faint);
        }
    }
    let mut turns = false;
    let mut from = PADDING;
    if let Some(step) = &row.step {
        (from, turns) = branch(ui, row, step, (whole, names), words);
    }
    let icon = names.part(from, from + ICON);
    let icon = rect(icon.area.min.x, icon.area.center().y - 0.5 * ICON, ICON, ICON);
    let drawing = drawing(row, (ICON * ui.ctx.pixels_per_point()).ceil() as u32, desktop);
    let is_beside = row.step.as_ref().is_some_and(|step| step.is_beside);
    ui.faded(if is_beside { 0.55 } else { 1.0 }, |ui| {
        show_icon(ui, icon, &drawing);
        let texts = names.part(from + ICON + 10.0, names.wide() - 6.0);
        let note = note(row, columns);
        let (high, middle) = (18.0, texts.area.height() * 0.5);
        let first = texts.line(if note.is_empty() { middle - 0.5 * high } else { middle - high }, high);
        let hidden = row.step.as_ref().filter(|step| !step.is_open && step.below > 0);
        let hidden = hidden.map(|step| format!("+{}", step.below)).unwrap_or_default();
        let room = first.wide() - if hidden.is_empty() { 0.0 } else { 44.0 };
        let used = write(ui, first.part(0.0, room), &row.name, &NAME, ink);
        write(ui, first.part(used + 8.0, first.wide()), &hidden, &NOTE, faint);
        write(ui, texts.line(middle, high), &note, &NOTE, faint);
    });
    let values = columns.iter().filter(|(column, _)| *column != Column::Command).map(|(column, _)| {
        format!("{} {}", words.say(name_of(*column, row.spent.is_some())), text_of(row, *column, words))
    });
    let told = || [row.name.clone()].into_iter().chain(values).collect::<Vec<_>>().join(", ");
    ui.describe(|| {
        let mut node = AccessNode::new(response.id, Role::ListItem, place.area, told()).toggled(is_chosen);
        node.expanded = row.step.as_ref().filter(|step| step.below > 0).map(|step| step.is_open);
        node
    });
    let key = || row.key.clone();
    if turns {
        seen.did = Some(Did::Turn(key()));
    } else if response.double_clicked {
        seen.did = Some(Did::Open(key()));
    } else if response.clicked {
        seen.did = Some(Did::Choose(key()));
    } else if response.secondary_clicked {
        seen.did = Some(Did::Menu(key(), response.pointer.unwrap_or(place.area.center())));
    }
}

/// The lines that lead to a row from those above it, and the arrow that folds what is below it. Says where the rest of the
/// row begins, and whether the arrow was clicked.
fn branch(ui: &mut Ui, row: &Row, step: &Step, (whole, names): (Lay, Lay), words: &Words) -> (f32, bool) {
    // Far down only the last steps are seen, so that there is room for the name.
    let most = ((0.4 * names.wide()) / STEP) as usize;
    let goes_on = &step.goes_on[step.goes_on.len().saturating_sub(most)..];
    let color = ui.surface.secondary().fade(0.4);
    let start = 6.0;
    let middle = whole.area.center().y.round();
    for (number, goes_on_here) in goes_on.iter().enumerate() {
        let is_last = number + 1 == goes_on.len();
        let from = start + number as f32 * STEP;
        let cell = whole.part(from, from + STEP);
        let x = whole.part(from + 0.5 * ARROW, from + 0.5 * ARROW).area.min.x.round();
        if *goes_on_here || is_last {
            let bottom = if *goes_on_here { whole.area.max.y } else { middle };
            ui.painter().fill(rect(x, whole.area.min.y, 1.0, bottom - whole.area.min.y), 0.0, color);
        }
        if is_last {
            let side = cell.part(0.5 * ARROW, STEP + if step.below > 0 { 0.0 } else { 0.7 * ARROW });
            ui.painter().fill(rect(side.area.min.x, middle, side.wide(), 1.0), 0.0, color);
        }
    }
    let from = start + goes_on.len() as f32 * STEP;
    let end = from + ARROW + 2.0;
    if step.below == 0 {
        return (end, false);
    }
    let place = whole.part(from, from + ARROW).area;
    let id = ui.name(("fold", &row.key));
    let response = ui.interact(id, place, Sense::Click);
    let ink = if response.hovered { ui.surface.text() } else { ui.surface.secondary() };
    let icon = match (step.is_open, words.is_from_right()) {
        (true, _) => Icon::ChevronDown,
        (false, false) => Icon::ChevronRight,
        (false, true) => Icon::ChevronLeft,
    };
    ui.painter().icon(place.center(), 13.0, icon, ink);
    (end, response.clicked)
}
