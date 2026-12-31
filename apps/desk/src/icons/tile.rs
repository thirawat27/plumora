//! One icon with its name below it.

use std::ffi::OsStr;
use std::sync::Arc;

use alovira::text::{TextAlign, TextLayout};
use alovira::{Color, Corners, Id, Motion, Rect, TextStyle, Ui, rect, vec2};
use plumora_look::files::{FOLDER, of_file};
use plumora_look::{Desktop, Icon, layout, show_icon};
use unicode_segmentation::UnicodeSegmentation;

use super::files::{File, Kind};
use crate::ink::write;
use plumora_files::halves;
use plumora_look::Light;

pub const ICON: f32 = 48.0;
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
    (title, icon): (&str, &Icon),
    state: State,
) {
    let ground = cell.shrink(AROUND);
    let id = Id::new(("icon", name));
    let light = if state.is_chosen { 1.0 } else { f32::from(u8::from(state.is_hovered)) * 0.4 };
    let light = ui.ctx.animate(id.with("light"), light, Motion::SMOOTH);
    let lines = LINES[usize::from(state.is_alone)];
    let wide = ground.width() - 6.0;
    let text = (!state.is_named).then(|| shortened(ui, title, wide, lines));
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
        show_icon(ui, icon_place(cell), icon);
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
    ui.painter().fill(place, Corners::Round(CORNERS), Color::WHITE.fade(0.14));
    ui.painter().stroke(place, Corners::Round(CORNERS), 1.5, Color::WHITE.fade(0.6));
}

/// A long name is cut in its middle, because its end says what it is.
fn shortened(ui: &mut Ui, title: &str, wide: f32, lines: usize) -> Arc<TextLayout> {
    let style = TEXT.max_lines(lines);
    let whole = layout(ui, title, &style, Some(wide));
    if !whole.is_shortened() {
        return whole;
    }
    let id = Id::new(("name", title, wide.to_bits(), lines));
    let known: Option<String> = ui.ctx.try_get(id);
    let text = known.unwrap_or_else(|| {
        let text = cut(title, &mut |text| !layout(ui, text, &style, Some(wide)).is_shortened());
        ui.ctx.set(id, text.clone());
        text
    });
    layout(ui, &text, &style, Some(wide))
}

/// As much of the beginning as `fits`, and the last letters. Signs that belong together stay together.
fn cut(title: &str, fits: &mut dyn FnMut(&str) -> bool) -> String {
    /// So many letters before the end of the name stay as well.
    const LAST: usize = 4;
    let (stem, end) = halves(OsStr::new(title));
    let (stem, end) = (stem.to_str().unwrap_or(title), end.to_str().unwrap_or_default());
    let letters: Vec<(usize, &str)> = stem.grapheme_indices(true).collect();
    let tail = letters.iter().rev().nth(LAST - 1).map_or(0, |(at, _)| *at);
    let with = |count: usize| {
        let head = letters.get(count).map_or(stem, |(at, _)| &stem[..*at]);
        format!("{}…{}{end}", head.trim_end(), stem[tail..].trim_start())
    };
    let (mut least, mut most) = (0, letters.len().saturating_sub(LAST));
    while least < most {
        let middle = (least + most).div_ceil(2);
        if fits(&with(middle)) { least = middle } else { most = middle - 1 }
    }
    with(least)
}

#[cfg(test)]
mod tests {
    use unicode_segmentation::UnicodeSegmentation;

    use super::cut;

    #[test]
    fn a_long_name_keeps_its_end() {
        let of = |title: &str, most: usize| cut(title, &mut |text| text.graphemes(true).count() <= most);
        assert_eq!(of("a very long name of a file 2026.pdf", 16), "a very…2026.pdf");
        assert_eq!(of("archive of everything.tar.gz", 18), "archiv…hing.tar.gz");
        assert_eq!(of("no end at all here", 9), "no e…here");
        // A letter keeps the signs above and below it.
        assert_eq!(of("ที่นี่ที่นี่ที่นี่ที่นี่", 7), "ที่นี่…ที่นี่ที่นี่");
        assert_eq!(of("長い名前の書類です完成版.docx", 13), "長い名…す完成版.docx");
        assert_eq!(of("short name.pdf", 1), "…name.pdf");
    }
}
