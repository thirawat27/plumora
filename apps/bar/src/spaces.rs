//! The workspaces of a screen on its bar: one little screen for each.

use alovira::{Color, Corners, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::surface::{ScreenId, Space};
use plumora_look::{Desktop, layout};

use crate::rail::BUTTON;
use crate::teller::Teller;

const NUMBER: TextStyle = TextStyle::new(15.0).weight(Weight::Bold).max_lines(1);
/// Of one workspace, along the bar.
const LONG: f32 = 40.0;
const PADDING: f32 = 4.0;
const HEIGHT: f32 = 36.0;

pub fn long(screen: ScreenId, desktop: &Desktop) -> f32 {
    let count = here(screen, desktop).count();
    if count == 0 { 0.0 } else { count as f32 * LONG + 2.0 * PADDING }
}

fn here(screen: ScreenId, desktop: &Desktop) -> impl Iterator<Item = &Space> {
    desktop.spaces.iter().filter(move |space| space.screen == screen)
}

pub fn show(ui: &mut Ui, teller: &mut Teller, start: f32, screen: ScreenId, desktop: &mut Desktop) {
    let long = long(screen, desktop);
    if long == 0.0 {
        return;
    }
    let rail = teller.rail;
    let around = |place: Rect| {
        let size = place.size() * HEIGHT / BUTTON;
        let size = if rail.is_upright { vec2(size.x, place.height()) } else { vec2(place.width(), size.y) };
        Rect::from_center_size(place.center(), size)
    };
    let ground = ui.surface.fill().fade(0.6);
    ui.painter().fill(around(rail.place(start, long)), 11.0, ground);
    let mut chosen = None;
    for (index, space) in here(screen, desktop).enumerate() {
        let place = rail.place(start + PADDING + index as f32 * LONG, LONG);
        let response = plumora_look::button(ui, ("workspace", index), around(place).shrink(2.0), false);
        show_one(ui, place, space);
        let name = desktop.words.fill("Workspace {number}", &[("number", &space.number.to_string())]);
        teller.tell(ui, &response, place, &name);
        if response.clicked && !space.active {
            chosen = Some(space.id);
        }
    }
    if let Some(space) = chosen {
        desktop.go_to(space);
    }
}

/// A screen on its foot, filled when it is the one that is seen.
fn show_one(ui: &mut Ui, place: Rect, space: &Space) {
    let accent = ui.ctx.theme.accent;
    let (line, ink) = match space {
        Space { active: true, .. } => (accent, accent.contrasting()),
        Space { calls: true, .. } => (plumora_look::CALLS, ui.surface.text()),
        _ => (ui.surface.secondary(), ui.surface.text()),
    };
    if space.active {
        ui.painter().fill(place.shrink(3.0), 9.0, accent.fade(0.2));
    }
    let middle = place.center();
    let screen = Rect::from_center_size(middle - vec2(0.0, 3.0), vec2(28.0, 20.0));
    let foot = |ui: &mut Ui, wide: Rect, color: Color| ui.painter().fill(wide, Corners::Capsule, color);
    foot(ui, rect(middle.x - 1.0, screen.max.y, 2.0, 5.0), line);
    foot(ui, rect(middle.x - 6.0, screen.max.y + 4.0, 12.0, 2.0), line);
    if space.active {
        ui.painter().fill(screen, 5.0, line);
    } else {
        ui.painter().stroke(screen, 5.0, 1.6, line);
    }
    let number = layout(ui, &space.number.to_string(), &NUMBER, None);
    ui.painter().text_centered(screen, &number, ink, 1.0);
}
