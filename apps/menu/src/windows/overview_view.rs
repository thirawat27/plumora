//! Draws the overview: the workspaces in a row at the top, and below them the windows of the one that is seen.

use alovira::{Color, Corners, Cursor, Icon, Motion, Rect, Sense, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::surface::{ScreenId, Window, WindowId};
use plumora_look::words::to_say;
use plumora_look::{
    CALLS, Desktop, Picture, button, layout, panel, picture, show_icon, show_picture, show_window, space_name, told,
    told_choice,
};

use super::plan::plan;
use super::sheet::{Does, Goal, HEAD, INNER, LINE, Pull, Seen, Sheet, pulled};
use super::write_centered;

const SCREEN: Picture = picture!("icons", "display");
/// Above the wallpaper.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.35);
const TITLE: TextStyle = TextStyle::new(13.5).max_lines(1);
const NAME: TextStyle = TextStyle::new(12.5).max_lines(1);
const LARGE: TextStyle = TextStyle::new(20.0).weight(Weight::Bold).max_lines(1);
const CORNERS: f32 = 14.0;
const CROSS: f32 = 24.0;

pub struct Shown {
    pub does: Option<Does>,
    /// How large each window is shown, in pixels.
    pub sizes: Vec<(WindowId, (u32, u32))>,
}

pub fn draw(
    ui: &mut Ui,
    (sheet, seen): (&Sheet, &Seen),
    (marked, pull): (Option<WindowId>, Option<Pull>),
    desktop: &Desktop,
) -> Shown {
    let mut shown = Shown { does: None, sizes: Vec::new() };
    let id = ui.name("ground");
    let light = ui.ctx.animate(id.with("light"), 1.0, Motion::SMOOTH);
    ui.painter().fill(sheet.all, 0.0, DIM.fade(light));
    if ui.interact(id, sheet.all, Sense::Click).clicked {
        shown.does = Some(Does::Close);
    }
    let pull = pull.filter(|pull| pull.is_far);
    let goal = pull.and_then(|pull| sheet.goal(pull.at, seen));
    for number in 0..seen.spaces.len() {
        show_space(ui, (sheet, seen), number, goal, &mut shown, desktop);
    }
    show_beside(ui, (sheet, seen), goal, &mut shown, desktop);
    if seen.windows.is_empty() {
        let text = layout(ui, desktop.words.say(to_say("No windows here")), &LARGE, None);
        ui.painter().text_centered(sheet.room, &text, Color::WHITE.fade(0.85), 1.0);
    }
    for (number, window) in seen.windows.iter().enumerate() {
        let place = sheet.window(seen, number);
        if pull.is_some_and(|pull| pull.window == window.id) {
            ui.painter().stroke(place, Corners::Round(CORNERS), 2.0, Color::WHITE.fade(0.35));
        } else {
            show_one(ui, sheet, place, (window, marked == Some(window.id)), &mut shown, desktop);
        }
    }
    // It lies above everything else.
    if let Some(pull) = pull
        && let Some(number) = seen.windows.iter().position(|window| window.id == pull.window)
    {
        let (window, size) = (&seen.windows[number], sheet.window(seen, number).size());
        let place = pulled(&pull, size);
        panel(ui, place, CORNERS);
        show_window(ui, place.shrink(INNER), (window.id, &window.program), 56.0, desktop);
        shown.sizes.push((window.id, pixels(ui, sheet.window(seen, number).shrink(INNER))));
        ui.ctx.set_cursor(Cursor::Grab);
        ui.ctx.request_repaint();
    }
    shown
}

fn pixels(ui: &Ui, place: Rect) -> (u32, u32) {
    let size = place.size() * ui.ctx.pixels_per_point();
    (size.x.ceil().max(1.0) as u32, size.y.ceil().max(1.0) as u32)
}

/// A card, with a colored strip for its name and a line between both. The one that is meant has a strong edge.
fn card(ui: &mut Ui, place: Rect, strip: Rect, (chosen, light): (Option<Color>, f32)) {
    panel(ui, place, CORNERS);
    let fill = ui.surface.fill().fade(light);
    ui.painter().fill(place, CORNERS, fill);
    let (accent, is_dark) = (ui.ctx.theme.accent, ui.ctx.theme.dark);
    let color = chosen.unwrap_or(accent);
    let is_above = strip.min.y <= place.min.y;
    let corners = if is_above { [CORNERS, CORNERS, 0.0, 0.0] } else { [0.0, 0.0, CORNERS, CORNERS] };
    let tint = match (chosen.is_some(), is_dark) {
        (true, _) => 0.36,
        (false, true) => 0.2,
        (false, false) => 0.13,
    };
    ui.painter().fill(strip, Corners::Each(corners), color.fade(tint));
    let line = if is_above { strip.max.y } else { strip.min.y };
    ui.painter().fill(rect(place.min.x, line - 0.5, place.width(), 1.0), 0.0, color.fade(0.5));
    let (wide, line) = match chosen {
        Some(color) => (3.0, color),
        None => (1.5, if is_dark { Color::WHITE.fade(0.4) } else { accent.fade(0.6) }),
    };
    ui.painter().stroke(place, Corners::Round(CORNERS), wide, line);
}

fn cross(ui: &mut Ui, name: (&str, u32), place: Rect, words: &str) -> bool {
    let response = button(ui, name, place, false);
    told(ui, &response, place, words);
    let ink = ui.surface.text();
    ui.painter().icon(place.center(), 14.0, Icon::Close, ink);
    response.clicked
}

/// A window with its title above it.
fn show_one(
    ui: &mut Ui,
    sheet: &Sheet,
    place: Rect,
    (window, is_marked): (&Window, bool),
    shown: &mut Shown,
    desktop: &Desktop,
) {
    let id = ui.name(("window", window.id.0));
    let response = ui.interact(id, place, Sense::Drag);
    let strip = rect(place.min.x, place.min.y, place.width(), HEAD);
    let chosen = is_marked.then_some(ui.ctx.theme.accent);
    card(ui, place, strip, (chosen, if response.hovered { 0.6 } else { 0.0 }));
    let head = rect(place.min.x + INNER, place.min.y, place.width() - 2.0 * INNER, HEAD);
    let along = |from: f32, wide: f32| if sheet.is_mirrored { head.max.x - from - wide } else { head.min.x + from };
    let middle = head.center().y;
    let size = 18.0;
    let icon = desktop.programs.icon_of_window(&window.program, (size * ui.ctx.pixels_per_point()).round() as u32);
    show_icon(ui, rect(along(2.0, size), middle - size / 2.0, size, size), &icon);
    let name = if window.title.trim().is_empty() {
        desktop.words.say(to_say("Window without a name")).to_string()
    } else {
        window.title.clone()
    };
    told_choice(ui, &response, place, &name, is_marked);
    let text = layout(ui, &name, &TITLE, Some((head.width() - size - CROSS - 18.0).max(1.0)));
    let ink = ui.surface.text();
    ui.painter().text(vec2(along(size + 10.0, text.size.x).round(), (middle - text.size.y / 2.0).round()), &text, ink);
    let picture = rect(head.min.x, head.max.y + INNER, head.width(), (place.max.y - 2.0 * INNER - head.max.y).max(1.0));
    show_window(ui, picture, (window.id, &window.program), 64.0, desktop);
    shown.sizes.push((window.id, pixels(ui, picture)));
    let end = rect(along(head.width() - CROSS, CROSS), middle - CROSS / 2.0, CROSS, CROSS);
    let is_on_cross = ui.ctx.input.pointer.is_some_and(|pointer| end.contains(pointer));
    if cross(ui, ("close", window.id.0), end, desktop.words.say("Close")) {
        shown.does = Some(Does::End(window.id));
    } else if let Some(at) = response.pointer.filter(|_| response.pressed && !is_on_cross) {
        let pull =
            Pull { window: window.id, screen: ScreenId::default(), hold: at - place.min, from: at, at, is_far: false };
        shown.does = Some(Does::Take(pull));
    }
}

/// A workspace with its windows, very small.
fn show_space(
    ui: &mut Ui,
    (sheet, seen): (&Sheet, &Seen),
    number: usize,
    goal: Option<Goal>,
    shown: &mut Shown,
    desktop: &Desktop,
) {
    let (space, place, windows) = (&seen.spaces[number], sheet.spaces[number], &seen.all[number]);
    let is_goal = goal == Some(Goal::Space(space.number));
    let id = ui.name(("workspace", space.id.0));
    let response = ui.interact(id, place, Sense::Click);
    let light = if is_goal {
        1.0
    } else if response.hovered {
        0.7
    } else {
        0.0
    };
    let accent = ui.ctx.theme.accent;
    let chosen = (space.active || is_goal).then_some(accent).or(space.calls.then_some(CALLS));
    card(ui, place, rect(place.min.x, place.max.y - LINE, place.width(), LINE), (chosen, light));
    if let Some(paper) = seen.paper {
        // Inside of the edge.
        let inner = place.shrink(if chosen.is_some() { 1.5 } else { 0.75 });
        let inner = rect(inner.min.x, inner.min.y, inner.width(), place.max.y - LINE - 0.5 - inner.min.y);
        let round = CORNERS - 1.0;
        ui.painter().image(inner, Corners::Each([round, round, 0.0, 0.0]), paper);
    }
    let room = rect(place.min.x + 6.0, place.min.y + 6.0, place.width() - 12.0, place.height() - LINE - 12.0);
    let shape = vec2(room.width(), room.height());
    let plan = plan(shape, windows.len().max(1), (shape, 0.0), 4.0);
    for (at, window) in windows.iter().enumerate() {
        let small = plan.place(room, windows.len(), 4.0, at, sheet.is_mirrored);
        show_window(ui, small, (window.id, &window.program), 32.0, desktop);
        if !space.active {
            shown.sizes.push((window.id, pixels(ui, small)));
        }
    }
    let is_named = space.name != space.number.to_string();
    let name =
        if place.width() < 90.0 && !is_named { space.number.to_string() } else { space_name(space, &desktop.words) };
    told(ui, &response, place, &space_name(space, &desktop.words));
    below(ui, place, &name);
    let end = Rect::from_center_size(
        vec2(if sheet.is_mirrored { place.min.x + 15.0 } else { place.max.x - 15.0 }, place.min.y + 15.0),
        vec2(CROSS, CROSS),
    );
    if response.clicked {
        shown.does = Some(Does::Go(space.id));
    }
    let is_near = ui.ctx.input.pointer.is_some_and(|pointer| place.contains(pointer)) && !ui.ctx.input.down;
    // The button has to stay while it is held.
    if seen.spaces.len() > 1 && goal.is_none() && (is_near || ui.ctx.input.released || ui.ctx.input.down) {
        let is_seen = ui.ctx.input.pointer.is_some_and(|pointer| place.contains(pointer));
        if is_seen {
            panel(ui, end, CROSS / 2.0);
        }
        if is_seen && cross(ui, ("remove", space.id.0), end, desktop.words.say("Remove the workspace")) {
            shown.does = Some(Does::Remove(space.id));
        }
    }
}

fn below(ui: &mut Ui, place: Rect, name: &str) {
    let ink = ui.surface.text();
    let room = rect(place.min.x + 5.0, place.max.y - LINE, (place.width() - 10.0).max(1.0), LINE);
    write_centered(ui, room, name, &NAME, ink);
}

/// What else a window can be let go on: another screen, or a workspace that is still to be made.
fn show_beside(ui: &mut Ui, (sheet, seen): (&Sheet, &Seen), goal: Option<Goal>, shown: &mut Shown, desktop: &Desktop) {
    let accent = ui.ctx.theme.accent;
    if let Some(place) = sheet.add {
        let response = button(ui, "add", place, goal == Some(Goal::Between(seen.spaces.len() as u32 + 1)));
        told(ui, &response, place, desktop.words.say("New workspace"));
        ui.painter().stroke(place, Corners::Round(CORNERS), 1.5, Color::WHITE.fade(0.8));
        ui.painter().icon(place.center(), 22.0, Icon::Plus, Color::WHITE);
        if response.clicked {
            shown.does = Some(Does::Add);
        }
    }
    for (screen, place) in seen.others.iter().zip(&sheet.others) {
        let chosen = (goal == Some(Goal::Screen(screen.id))).then_some(accent);
        card(ui, *place, rect(place.min.x, place.max.y - LINE, place.width(), LINE), (chosen, 0.0));
        let size = (place.height() * 0.4).min(place.width() * 0.6);
        let middle = place.center() - vec2(0.0, LINE / 2.0);
        show_picture(ui, Rect::from_center_size(middle, vec2(size, size)), SCREEN);
        below(ui, *place, &screen.name);
    }
    if let Some(Goal::Between(number)) = goal
        && number as usize <= seen.spaces.len()
        && let Some(gap) = sheet.between(number)
    {
        let line = Rect::from_center_size(gap.center(), vec2(4.0, gap.height()));
        ui.painter().fill(line, Corners::Capsule, accent);
    }
}
