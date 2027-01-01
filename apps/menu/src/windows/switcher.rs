//! The windows from which somebody chooses while Alt is held. The window manager has the keys, and says which one is
//! chosen.

use std::sync::Arc;
use std::time::{Duration, Instant};

use alovira::text::TextLayout;
use alovira::{Color, Corners, Id, ImageId, Motion, Rect, TextStyle, Ui, Weight, rect, vec2};
use plumora_look::settings::{SWITCHER, Switcher};
use plumora_look::surface::{Area, Depth, Edges, Keys, Layer, Look, ScreenId, Window, WindowId, Wish};
use plumora_look::words::to_say;
use plumora_look::{Desktop, arrives, button, edged, layout, mark, rise, show_icon, show_window, told_choice};

use super::plan::{Plan, plan};
use super::write_centered;

pub const NAME: &str = "plumora-switcher";

/// Whoever only goes to the window before lets go sooner, and wants to see nothing.
const WAIT: Duration = Duration::from_millis(120);

const TITLE: TextStyle = TextStyle::new(13.5).max_lines(1);
/// Of the window that gets the keyboard when Alt goes up.
const CHOSEN: TextStyle = TITLE.weight(Weight::Bold);
/// So much is seen of the others, so that the eye goes to the chosen one.
const OTHERS: f32 = 0.6;
/// Above what is open, which is seen as through frosted glass.
const DIM: Color = Color::rgba(0.0, 0.0, 0.0, 0.25);
const CORNERS: f32 = 18.0;
/// Between the panel and what is in it, and between that and the edges of the screen.
const PADDING: f32 = 12.0;
const AROUND: f32 = 24.0;
const BETWEEN: f32 = 6.0;
/// Around what stands in one place.
const INNER: f32 = 10.0;
const HEAD: f32 = 26.0;
const ICON: f32 = 18.0;
const ROW: f32 = 40.0;
/// Of the name of the chosen window below the icons.
const FOOT: f32 = 30.0;

pub fn layers(desktop: &Desktop) -> Vec<Layer> {
    let chosen = desktop.choosing.as_ref().filter(|choosing| !choosing.windows.is_empty());
    let layer = |_| {
        let screen = desktop.used_screen().or(desktop.screens.first()).map(|screen| screen.id);
        Layer {
            name: NAME,
            screen: screen.unwrap_or_default(),
            depth: Depth::Overlay,
            edges: Edges { top: true, bottom: true, left: true, right: true },
            size: (0, 0),
            // Also over the bar, which nobody can use meanwhile.
            keeps: -1,
            // The window manager keeps them while Alt is held.
            keys: Keys::Never,
        }
    };
    chosen.map(layer).into_iter().collect()
}

pub fn draw(ui: &mut Ui, screen: ScreenId, desktop: &mut Desktop) -> Look {
    let nothing = Look { input: Some(Vec::new()), blurred: Vec::new() };
    let Some(choosing) = desktop.choosing.clone() else { return nothing };
    // The layer is a new one each time, and so is what it remembers.
    let id = Id::new("since when somebody chooses");
    let before = ui.ctx.get::<Option<Instant>>(id);
    if before.is_none() {
        // While nothing of this is on the screen.
        desktop.ask_for_glance(screen);
    }
    let since = before.unwrap_or_else(Instant::now);
    ui.ctx.set(id, Some(since));
    if let Some(rest) = WAIT.checked_sub(since.elapsed()).filter(|rest| !rest.is_zero()) {
        ui.ctx.request_repaint_after(rest);
        return nothing;
    }
    let of = |id: &WindowId| desktop.windows.iter().find(|window| window.id == *id).cloned();
    let windows: Vec<Window> = choosing.windows.iter().filter_map(of).collect();
    let Some(chosen) = windows.iter().position(|window| window.id == choosing.chosen) else { return nothing };
    let style = desktop.settings.get(&SWITCHER);
    let sheet = Sheet::new(ui.area(), style, windows.len(), desktop.words.is_from_right());
    behind(ui, desktop);
    rise(ui, |ui| panel(ui, &sheet, (&windows, chosen), desktop))
}

fn panel(ui: &mut Ui, sheet: &Sheet, (windows, chosen): (&[Window], usize), desktop: &mut Desktop) -> Look {
    edged(ui, sheet.panel, CORNERS);
    let scale = ui.ctx.pixels_per_point();
    let shown = sheet.picture(sheet.place(0)).size() * scale;
    let shown = (shown.x.ceil() as u32, shown.y.ceil() as u32);
    let pictures = if sheet.style == Switcher::Pictures { windows } else { &[] };
    desktop.watch(pictures.iter().map(|window| (window.id, shown)).collect());
    let mut wanted = None;
    let first = sheet.first(chosen);
    // It goes from one window to the next.
    let chosen_id = ui.name("chosen");
    let goes = ui.ctx.animate_rect(chosen_id, sheet.place(chosen - first), Motion::SNAP);
    mark(ui, goes);
    let accent = ui.ctx.theme.accent;
    ui.painter().stroke(goes, Corners::Round(12.0), 3.0, accent);
    for (number, window) in windows.iter().enumerate().skip(first).take(sheet.fit) {
        let (place, is_chosen) = (sheet.place(number - first), number == chosen);
        let id = Id::new(("seen", window.id));
        let seen = ui.ctx.animate(id, if is_chosen { 1.0 } else { OTHERS }, Motion::SNAP);
        if ui.faded(seen, |ui| show_one(ui, sheet, place, (window, is_chosen), desktop)) {
            wanted = Some(window.id);
        }
    }
    if sheet.style == Switcher::Icons {
        let name = title(&windows[chosen], desktop);
        let room = rect(sheet.room.min.x, sheet.room.max.y, sheet.room.width(), FOOT);
        let ink = ui.surface.text();
        write_centered(ui, room, &name, &TITLE, ink);
    }
    if let Some(window) = wanted {
        desktop.wish(window, Wish::Use);
    }
    let (min, size) = (sheet.panel.min, sheet.panel.size());
    let area = Area::new(min.x as i32, min.y as i32, size.x as i32, size.y as i32);
    Look { input: Some(vec![area]), blurred: area.rounded(CORNERS as i32) }
}

fn title(window: &Window, desktop: &Desktop) -> String {
    if window.title.trim().is_empty() {
        return desktop.words.say(to_say("Window without a name")).into();
    }
    window.title.clone()
}

struct Sheet {
    panel: Rect,
    /// What is within it.
    room: Rect,
    plan: Plan,
    style: Switcher,
    /// How many there are, and how many of them are seen at once.
    count: usize,
    fit: usize,
    is_mirrored: bool,
}

impl Sheet {
    fn new(all: Rect, style: Switcher, count: usize, is_mirrored: bool) -> Self {
        let foot = if style == Switcher::Icons { FOOT } else { 0.0 };
        let free = all.size() - vec2(1.0, 1.0) * 2.0 * (AROUND + PADDING) - vec2(0.0, foot);
        let (plan, fit) = match style {
            Switcher::Pictures => {
                let most = (vec2(316.0, 178.0 + HEAD + 3.0 * INNER), HEAD + 3.0 * INNER);
                // A row is read more easily than a column, and a screen is wide.
                (plan(free, count, most, BETWEEN).in_rows(free, count, BETWEEN), count)
            }
            Switcher::Icons => {
                let plan = plan(free, count, (vec2(92.0, 92.0), 0.0), BETWEEN);
                (plan.in_rows(free, count, BETWEEN), count)
            }
            Switcher::Names => {
                let fit = ((free.y + BETWEEN) / (ROW + BETWEEN)).max(1.0) as usize;
                (Plan { columns: 1, size: vec2(free.x.min(460.0), ROW) }, fit.min(count))
            }
        };
        let rows = fit.div_ceil(plan.columns);
        let long = |many: usize, one: f32| many as f32 * (one + BETWEEN) - BETWEEN;
        // The name of a window needs some room below a single icon.
        let least = if foot > 0.0 { 260.0_f32.min(free.x) } else { 0.0 };
        let size = vec2(long(plan.columns.min(fit), plan.size.x).max(least), long(rows, plan.size.y));
        let whole = size + vec2(2.0 * PADDING, 2.0 * PADDING + foot);
        let corner = all.center() - whole * 0.5;
        let panel = rect(corner.x.round(), corner.y.round(), whole.x, whole.y);
        let room = rect(panel.min.x + PADDING, panel.min.y + PADDING, size.x, size.y);
        Self { panel, room, plan, style, count, fit, is_mirrored }
    }

    /// The first one that is seen, so that the chosen one is among them.
    fn first(&self, chosen: usize) -> usize {
        chosen.saturating_sub(self.fit / 2).min(self.count - self.fit)
    }

    fn place(&self, number: usize) -> Rect {
        self.plan.place(self.room, self.fit, BETWEEN, number, self.is_mirrored)
    }

    /// Of the window, below its title.
    fn picture(&self, place: Rect) -> Rect {
        let top = place.min.y + INNER + HEAD;
        rect(place.min.x + INNER, top, place.width() - 2.0 * INNER, place.max.y - INNER - top)
    }
}

/// Says whether it was clicked.
fn show_one(ui: &mut Ui, sheet: &Sheet, place: Rect, (window, is_chosen): (&Window, bool), desktop: &Desktop) -> bool {
    let response = button(ui, ("choose", window.id.0), place, false);
    told_choice(ui, &response, place, &title(window, desktop), is_chosen);
    let clicked = response.clicked;
    let icon = |ui: &mut Ui, place: Rect| {
        let pixels = (place.width() * ui.ctx.pixels_per_point()).round() as u32;
        show_icon(ui, place, &desktop.programs.icon_of_window(&window.program, pixels));
    };
    if sheet.style == Switcher::Icons {
        icon(ui, Rect::from_center_size(place.center(), place.size() * 0.66));
        return clicked;
    }
    let head = match sheet.style {
        Switcher::Names => place.shrink(INNER),
        _ => rect(place.min.x + INNER, place.min.y + INNER / 2.0, place.width() - 2.0 * INNER, HEAD),
    };
    let size = if sheet.style == Switcher::Names { 24.0 } else { ICON };
    let line = layout(
        ui,
        &title(window, desktop),
        if is_chosen { &CHOSEN } else { &TITLE },
        Some((head.width() - size - 8.0).max(1.0)),
    );
    icon(ui, rect(along(head, 0.0, size, sheet.is_mirrored), head.center().y - size / 2.0, size, size));
    write(ui, head, size + 8.0, &line, sheet.is_mirrored);
    if sheet.style == Switcher::Pictures {
        show_window(ui, sheet.picture(place), (window.id, &window.program), 56.0, desktop);
    }
    clicked
}

/// Everything stays where it is, but nothing except the panel is to be looked at.
fn behind(ui: &mut Ui, desktop: &mut Desktop) {
    let id = Id::new("what lies behind the windows to choose from");
    if let Some(seen) = desktop.glance() {
        let image = ui.ctx.add_image(seen.size.0, seen.size.1, seen.pixels);
        ui.ctx.set(id, image);
    }
    let all = ui.area();
    let there = arrives(ui, "behind");
    if let Some(image) = ui.ctx.get::<Option<ImageId>>(id) {
        ui.faded(there, |ui| ui.painter().image(all, 0.0, image));
    }
    ui.painter().fill(all, 0.0, DIM.fade(there));
}

fn along(row: Rect, from: f32, wide: f32, is_mirrored: bool) -> f32 {
    if is_mirrored { row.max.x - from - wide } else { row.min.x + from }
}

fn write(ui: &mut Ui, row: Rect, from: f32, text: &Arc<TextLayout>, is_mirrored: bool) {
    let at = vec2(along(row, from, text.size.x, is_mirrored).round(), (row.center().y - text.size.y / 2.0).round());
    let ink = ui.surface.text();
    ui.painter().text(at, text, ink);
}

#[cfg(test)]
mod tests {
    use alovira::rect;
    use plumora_look::settings::Switcher;

    use super::{AROUND, Sheet};

    #[test]
    fn icons_stand_beside_each_other() {
        let sheet = |count| Sheet::new(rect(0.0, 0.0, 1366.0, 768.0), Switcher::Icons, count, false);
        assert_eq!((sheet(4).plan.columns, sheet(20).plan.columns), (4, 13));
    }

    #[test]
    fn pictures_stand_beside_each_other_first() {
        let columns = |count| Sheet::new(rect(0.0, 0.0, 1366.0, 768.0), Switcher::Pictures, count, false).plan.columns;
        assert_eq!((columns(2), columns(3), columns(7)), (2, 3, 4));
    }

    #[test]
    fn it_fits_on_every_screen() {
        for (wide, high) in [(800.0, 480.0), (1024.0, 600.0), (3840.0, 2160.0)] {
            for style in [Switcher::Pictures, Switcher::Icons, Switcher::Names] {
                for count in [1, 2, 7, 40] {
                    let all = rect(0.0, 0.0, wide, high);
                    let sheet = Sheet::new(all, style, count, false);
                    let free = all.shrink(AROUND - 1.0);
                    assert!(free.contains(sheet.panel.min) && free.contains(sheet.panel.max), "{style:?} {count}");
                    for chosen in 0..count {
                        let first = sheet.first(chosen);
                        assert!((first..first + sheet.fit).contains(&chosen), "{style:?} {count} {chosen}");
                    }
                }
            }
        }
    }
}
