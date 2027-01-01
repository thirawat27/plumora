//! Draws the menu.

use alovira::{Corners, Icon, Rect, TextStyle, Ui, Vec2, Weight, rect, vec2};
use plumora_look::words::{Words, to_say};
use plumora_look::{
    Desktop, button, ground, layout, show_face, show_icon, show_picture, told, told_choice, told_heading, told_text,
};

use crate::disk::Disk;
use crate::entries::{Entry, Sign};
use crate::grid::{Form, Grid, HEADING, Way};
use crate::kinds::Part;

pub const CORNERS: f32 = 16.0;
/// Of the parts at the side.
pub const ROW: f32 = 37.0;
/// Between two groups of them, with a line in it.
const BETWEEN: f32 = 9.0;
/// Things beside each other have only a name, and below each other a few words more.
pub const TILES: Form = Form { columns: 2, high: 48.0 };
pub const ROWS: Form = Form { columns: 1, high: 48.0 };

const TITLE: TextStyle = TextStyle::new(14.0).max_lines(1);
const ABOUT: TextStyle = TextStyle::new(12.0).max_lines(1);
const HEAD: TextStyle = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
const NAME: TextStyle = TextStyle::new(14.0).weight(Weight::Bold).max_lines(1);
const LETTER: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1);

/// The panel, measured from the side at which people begin to read.
#[derive(Clone, Copy, Debug)]
pub struct Sheet {
    pub panel: Rect,
    pub is_mirrored: bool,
    /// How wide the longest name of a part is.
    pub name: f32,
}

impl Sheet {
    pub fn new(ui: &mut Ui, panel: Rect, parts: &[Part], words: &Words) -> Self {
        let wide = |part: &Part| layout(ui, words.say(part.title()), &TITLE, None).size.x;
        let name = parts.iter().map(wide).fold(0.0, f32::max).ceil();
        Self { panel, is_mirrored: words.is_from_right(), name }
    }

    fn at(&self, x: f32, y: f32, wide: f32, high: f32) -> Rect {
        let left = if self.is_mirrored { self.panel.max.x - x - wide } else { self.panel.min.x + x };
        rect(left, self.panel.min.y + y, wide, high)
    }

    pub fn search(&self) -> Rect {
        self.at(15.0, 16.0, self.panel.width() - 30.0, 36.0)
    }

    /// Less than usual on a small screen, and more where a language has long names.
    fn side(&self) -> f32 {
        let usual = (self.panel.width() * 0.265).clamp(60.0, 164.0);
        usual.max((self.name + 46.0).min(self.panel.width() * 0.34))
    }

    fn high(&self) -> f32 {
        (self.panel.height() - 64.0 - 82.0).max(40.0)
    }

    pub fn parts(&self) -> Rect {
        self.at(16.0, 64.0, self.side(), self.high())
    }

    pub fn page(&self) -> Rect {
        let left = 16.0 + self.side() + 18.0;
        self.at(left, 64.0, (self.panel.width() - left - 18.0).max(40.0), self.high())
    }

    fn foot(&self) -> f32 {
        self.panel.height() - 68.0
    }

    /// The same place in something else that is read from the same side.
    fn inside(&self, all: Rect, x: f32, wide: f32) -> Rect {
        let left = if self.is_mirrored { all.max.x - x - wide } else { all.min.x + x };
        rect(left, all.min.y, wide, all.height())
    }

    fn write(&self, ui: &mut Ui, room: Rect, text: &str, style: &TextStyle, ink: alovira::Color) {
        let text = layout(ui, text, style, Some(room.width().max(1.0)));
        let left = if self.is_mirrored { room.max.x - text.size.x } else { room.min.x };
        ui.painter().text(vec2(left.round(), (room.center().y - text.size.y / 2.0).round()), &text, ink);
    }
}

/// How far below the first one this part begins. The one after the last is where they end.
pub fn top_of(parts: &[Part], number: usize) -> f32 {
    let groups = parts.windows(2).take(number).filter(|two| two[0].group() != two[1].group()).count();
    number as f32 * ROW + groups as f32 * BETWEEN
}

/// The parts at the side. Says which one was clicked.
pub fn show_parts(
    ui: &mut Ui,
    sheet: &Sheet,
    (parts, chosen, rolled): (&[Part], Option<Part>, &mut f32),
    desktop: &Desktop,
) -> Option<Part> {
    let room = sheet.parts();
    ground(ui, room.expand2(vec2(6.0, 4.0)));
    let all = top_of(parts, parts.len());
    roll(ui, room, all, rolled);
    let mut clicked = None;
    ui.clipped(room, |ui| {
        for (number, part) in parts.iter().enumerate() {
            let top = room.min.y + top_of(parts, number) - *rolled;
            if number > 0 && parts[number - 1].group() != part.group() {
                let color = ui.surface.separator();
                let line = rect(room.min.x + 8.0, top - 0.5 * BETWEEN - 1.5, room.width() - 16.0, 1.0);
                ui.painter().fill(line, 0.0, color);
            }
            let row = rect(room.min.x, top, room.width(), ROW - 2.0);
            if row.max.y <= room.min.y || row.min.y >= room.max.y {
                continue;
            }
            let is_chosen = chosen == Some(*part);
            let response = button(ui, ("part", number), row, false);
            if is_chosen {
                let accent = ui.ctx.theme.accent.fade(if ui.ctx.theme.dark { 0.55 } else { 0.16 });
                ui.painter().fill(row, Corners::Round(12.0), accent);
            }
            if response.clicked {
                clicked = Some(*part);
            }
            let ink = ui.surface.text();
            ui.painter().icon(sheet.inside(row, 11.0, 20.0).center(), 18.0, part.icon(), ink);
            let title = desktop.words.say(part.title());
            told(ui, &response, row, title);
            sheet.write(ui, sheet.inside(row, 40.0, row.width() - 46.0), title, &TITLE, ink);
        }
    });
    show_rolled(ui, sheet, room, all, *rolled);
    clicked
}

/// Which entry was clicked, or clicked with the other button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Chosen(usize),
    Menu(usize),
}

pub fn show_page(
    ui: &mut Ui,
    sheet: &Sheet,
    (grid, form): (&Grid, Form),
    (entries, headings): (&[Entry], &[&str]),
    (marked, rolled): (Option<usize>, &mut f32),
    desktop: &Desktop,
) -> Option<Pressed> {
    let room = sheet.page();
    roll(ui, room, grid.high, rolled);
    let mut pressed = None;
    let place = |cell: Rect| place_of(sheet, cell, *rolled);
    ui.clipped(room, |ui| {
        for (top, heading) in grid.headings.iter().zip(headings) {
            let row = place(rect(0.0, *top, room.width(), HEADING));
            let ink = ui.surface.text();
            told_heading(ui, ("heading", heading), row, heading);
            sheet.write(ui, sheet.inside(row, 10.0, row.width() - 20.0), heading, &HEAD, ink);
        }
        for (number, (cell, entry)) in grid.cells.iter().zip(entries).enumerate() {
            let row = place(*cell);
            if row.max.y <= room.min.y || row.min.y >= room.max.y {
                continue;
            }
            // The same thing in the same place keeps its light.
            let row = rect(row.min.x, row.min.y, row.width(), row.height() - 2.0);
            let response = button(ui, ("entry", number, &entry.title), row, marked == Some(number));
            told_choice(ui, &response, row, &entry.title, marked == Some(number));
            if response.clicked {
                pressed = Some(Pressed::Chosen(number));
            }
            let is_here = room.contains(ui.ctx.input.pointer.unwrap_or(Vec2::splat(-1.0)));
            if response.hovered && is_here && ui.ctx.input.secondary_clicked {
                pressed = Some(Pressed::Menu(number));
            }
            show_entry(ui, sheet, row, entry, form, desktop);
        }
    });
    show_rolled(ui, sheet, room, grid.high, *rolled);
    pressed
}

fn show_entry(ui: &mut Ui, sheet: &Sheet, row: Rect, entry: &Entry, form: Form, desktop: &Desktop) {
    const ICON: f32 = 32.0;
    let icon = Rect::from_center_size(sheet.inside(row, 8.0, ICON).center(), Vec2::splat(ICON));
    let pixels = (ICON * ui.ctx.pixels_per_point()).round() as u32;
    match &entry.sign {
        Sign::Program(id) => {
            let program = desktop.programs.all().iter().find(|program| program.id == *id);
            show_icon(
                ui,
                icon,
                &program.map_or_else(
                    || desktop.programs.icon_called(id, pixels),
                    |program| desktop.programs.icon(program, pixels),
                ),
            );
        }
        Sign::Window(program) => show_icon(ui, icon, &desktop.programs.icon_of_window(program, pixels)),
        Sign::Picture(picture) => show_picture(ui, icon, *picture),
    }
    let text = sheet.inside(row, 49.0, row.width() - 57.0);
    let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
    if form.columns > 1 || entry.about.is_empty() {
        sheet.write(ui, text, &entry.title, &TITLE, ink);
        return;
    }
    let line = |top: f32, high: f32| rect(text.min.x, text.min.y + top, text.width(), high);
    sheet.write(ui, line(4.0, 21.0), &entry.title, &TITLE, ink);
    sheet.write(ui, line(24.0, 17.0), &entry.about, &ABOUT, quiet);
}

/// Where something of the page is on the screen.
pub fn place_of(sheet: &Sheet, cell: Rect, rolled: f32) -> Rect {
    let room = sheet.page();
    let left = if sheet.is_mirrored { room.max.x - cell.min.x - cell.width() } else { room.min.x + cell.min.x };
    rect(left, room.min.y + cell.min.y - rolled, cell.width(), cell.height())
}

/// A few words where nothing is.
pub fn show_nothing(ui: &mut Ui, sheet: &Sheet, text: &str) {
    let (room, ink) = (sheet.page(), ui.surface.secondary());
    let text = layout(ui, text, &TITLE.max_lines(3), Some(room.width() - 40.0));
    let place = room.center() - text.size / 2.0;
    told_text(ui, "nothing", room, text.text());
    ui.painter().text(vec2(place.x.round(), place.y.round()), &text, ink);
}

/// Where the buttons in the last line lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foot {
    Settings,
    Leave,
}

impl Foot {
    /// Nothing when this way leads out of the line.
    pub fn after(self, way: Way) -> Option<Self> {
        match way {
            Way::Up | Way::PageUp => None,
            Way::Back | Way::First => Some(Self::Settings),
            Way::On | Way::Last => Some(Self::Leave),
            Way::Down | Way::PageDown => Some(self),
        }
    }
}

/// Who is there, and the way to the settings and out. Says which one somebody wants to go.
pub fn show_foot(ui: &mut Ui, sheet: &Sheet, disk: &Disk, marked: Option<Foot>, words: &Words) -> Option<Foot> {
    let user = disk.user.as_str();
    let wide = sheet.panel.width();
    let line = sheet.at(15.0, sheet.foot(), wide - 30.0, 1.0);
    let color = ui.surface.separator();
    ui.painter().line(line.min, vec2(line.max.x, line.min.y), 1.0, color);
    let middle = sheet.foot() + 31.0;
    if let Some(first) = user.chars().find(|sign| sign.is_alphanumeric()) {
        let place = sheet.at(18.0, middle - 16.0, 32.0, 32.0);
        if !disk.face.as_ref().is_some_and(|face| show_face(ui, place, 0.5 * place.width(), face)) {
            let accent = ui.ctx.theme.accent;
            ui.painter().fill(place, Corners::Capsule, accent);
            let letter = layout(ui, &first.to_uppercase().to_string(), &LETTER, None);
            let at = place.center() - letter.size / 2.0;
            ui.painter().text(vec2(at.x.round(), at.y.round()), &letter, alovira::Color::WHITE);
        }
        let ink = ui.surface.text();
        sheet.write(ui, sheet.at(62.0, middle - 16.0, (wide - 62.0 - 112.0).max(1.0), 32.0), user, &NAME, ink);
    }
    let mut wanted = None;
    let all = [(98.0, Foot::Settings, alovira::icons::GEAR), (56.0, Foot::Leave, alovira::icons::POWER)];
    for (from_end, foot, icon) in all {
        let place = sheet.at(wide - from_end, middle - 20.0, 40.0, 40.0);
        let response = button(ui, ("foot", from_end as u32), place, marked == Some(foot));
        let name = match foot {
            Foot::Settings => to_say("Settings"),
            Foot::Leave => to_say("Log out or shut down"),
        };
        told_choice(ui, &response, place, words.say(name), marked == Some(foot));
        if response.clicked {
            wanted = Some(foot);
        }
        show_line_icon(ui, place, icon);
    }
    wanted
}

fn show_line_icon(ui: &mut Ui, place: Rect, icon: Icon) {
    let ink = ui.surface.text();
    ui.painter().icon(place.center(), 20.0, icon, ink);
}

/// Follows the wheel while the pointer is there.
fn roll(ui: &mut Ui, room: Rect, high: f32, rolled: &mut f32) {
    if ui.ctx.input.pointer.is_some_and(|pointer| room.contains(pointer)) {
        *rolled -= ui.ctx.input.scroll.y;
    }
    *rolled = rolled.clamp(0.0, (high - room.height()).max(0.0).ceil());
}

/// How much of it one sees, and where.
fn show_rolled(ui: &mut Ui, sheet: &Sheet, room: Rect, high: f32, rolled: f32) {
    if high <= room.height() {
        return;
    }
    let part = room.height() / high;
    let bar = sheet.inside(room, room.width() + 3.0, 3.0);
    let bar = rect(bar.min.x, room.min.y + rolled * part, 3.0, (room.height() * part).max(20.0));
    let color = ui.surface.separator();
    ui.painter().fill(bar, Corners::Capsule, color);
}

#[cfg(test)]
mod tests {
    use alovira::rect;

    use super::{BETWEEN, Part, ROW, Sheet, top_of};

    #[test]
    fn long_names_take_room_from_the_page() {
        let sheet = |name| Sheet { panel: rect(0.0, 0.0, 620.0, 500.0), is_mirrored: false, name };
        let (short, long, endless) = (sheet(80.0), sheet(150.0), sheet(900.0));
        assert_eq!((short.parts().width(), long.parts().width()), (164.0, 196.0));
        assert!(endless.parts().width() < 220.0);
        for sheet in [short, long, endless] {
            assert!(sheet.parts().max.x < sheet.page().min.x && sheet.page().max.x <= 620.0);
        }
    }

    #[test]
    fn only_groups_of_parts_stand_apart() {
        let parts = [Part::Favorites, Part::All, Part::Sets, Part::Places];
        let tops: Vec<f32> = (0..=parts.len()).map(|number| top_of(&parts, number)).collect();
        let all = [0.0, ROW, 2.0 * ROW + BETWEEN, 3.0 * ROW + BETWEEN, 4.0 * ROW + BETWEEN];
        assert_eq!(tops, all);
    }
}
