//! One icon with its name below it.

use std::path::Path;
use std::time::SystemTime;

use alovira::text::TextAlign;
use alovira::{Color, Corners, Id, Motion, Rect, TextStyle, Ui, rect, vec2};
use plumora_files::parts;
use plumora_look::files::{FOLDER, of_file};
use plumora_look::{Desktop, Icon, Photos, Seen, shortened};

use super::files::{File, Kind};
use crate::ink::write;
use plumora_look::Light;

pub const ICON: f32 = 48.0;
/// As wide as a picture is at most.
const PHOTO: f32 = 68.0;
const TEXT: TextStyle = TextStyle::new(13.0).align(TextAlign::Center);
/// A name has so many lines, and one that is chosen alone shows more of it.
const LINES: [usize; 2] = [2, 6];
/// Of what is lit, to its cell.
const AROUND: f32 = 3.0;
/// From there to the icon, and from the icon to the name.
const ABOVE: f32 = 7.0;
const BETWEEN: f32 = 5.0;
const CORNERS: f32 = 12.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub is_chosen: bool,
    /// No other one is chosen, so there is room for a long name.
    pub is_alone: bool,
    pub is_hovered: bool,
    /// It is on its way somewhere else.
    pub is_away: bool,
    /// A field stands where the name is.
    pub is_named: bool,
}

pub fn icon_of(file: &File, desktop: &Desktop, pixels: u32) -> Icon {
    match &file.kind {
        Kind::Folder => Icon::Drawing(FOLDER),
        Kind::File => Icon::Drawing(of_file(file.name.as_ref())),
        Kind::Program(program) => desktop.programs.icon(program, pixels),
    }
}

/// A picture shows itself and not a drawing.
pub fn is_photo(file: &File) -> bool {
    file.kind == Kind::File && of_file(file.name.as_ref()).name == "file-picture"
}

/// In place of the icon at `at`. Nothing as long as somebody reads it, and for one that cannot be read.
pub fn show_photo(ui: &mut Ui, photos: &mut Photos, at: Rect, photo: (&Path, Option<SystemTime>)) -> bool {
    let room = Rect::from_center_size(at.center(), vec2(PHOTO, at.height()));
    let Seen::At(place) = photos.show(ui, room, 6.0, photo) else { return false };
    // One that looks like the wallpaper has an edge as well.
    ui.painter().stroke(place, 6.0, 1.0, Color::WHITE.fade(0.7));
    true
}

pub fn icon_place(cell: Rect) -> Rect {
    rect((cell.center().x - ICON / 2.0).round(), cell.min.y + AROUND + ABOVE, ICON, ICON)
}

/// Where its name begins.
pub fn name_top(cell: Rect) -> f32 {
    icon_place(cell).max.y + BETWEEN
}

pub fn show(
    ui: &mut Ui,
    (cell, wallpaper): (Rect, &Light),
    name: impl std::hash::Hash,
    title: &str,
    state: State,
    draw: impl FnOnce(&mut Ui, Rect),
) {
    let ground = cell.shrink(AROUND);
    let id = Id::new(("icon", name));
    let light = if state.is_chosen { 1.0 } else { f32::from(u8::from(state.is_hovered)) * 0.4 };
    let light = ui.ctx.animate(id.with("light"), light, Motion::SMOOTH);
    let lines = LINES[usize::from(state.is_alone)];
    let wide = ground.width() - 6.0;
    let text = (!state.is_named).then(|| shortened(ui, parts(title), &TEXT.max_lines(lines), wide));
    let bottom = text.as_ref().map_or(0.0, |text| name_top(cell) + text.size.y + 4.0);
    let ground = rect(ground.min.x, ground.min.y, ground.width(), ground.height().max(bottom - ground.min.y));
    if light > 0.0 {
        let accent = ui.ctx.theme.accent;
        // What is dark or light behind it still shows, and the letters stand out from both.
        ui.painter().fill(ground, CORNERS, Color::rgba(0.05, 0.05, 0.12, 0.14).fade(light));
        ui.painter().fill(ground, CORNERS, accent.alpha(0.62).fade(light));
        ui.painter().stroke(ground, CORNERS, 1.0, Color::WHITE.fade(0.35 * light));
    }
    let seen = if state.is_away { 0.4 } else { 1.0 };
    ui.faded(seen, |ui| {
        draw(ui, icon_place(cell));
        if let Some(text) = &text {
            let origin = vec2((cell.center().x - wide / 2.0).round(), name_top(cell));
            // The one that is chosen has a ground of its own.
            let below = if state.is_chosen {
                0.0
            } else {
                wallpaper.under(Rect::from_min_size(origin, vec2(wide, text.size.y)), ui.area())
            };
            write(ui, origin, text, below);
        }
    });
}

/// Where the icons go that somebody carries.
pub fn show_goal(ui: &mut Ui, cell: Rect) {
    let place = cell.shrink(AROUND);
    // White alone is not seen on a light wallpaper.
    let accent = ui.ctx.theme.accent;
    ui.painter().fill(place, Corners::Round(CORNERS), accent.fade(0.2));
    ui.painter().stroke(place, Corners::Round(CORNERS), 1.5, accent.lerp(Color::WHITE, 0.25));
}
