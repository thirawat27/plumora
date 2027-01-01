//! Small parts that the whole window is made of.

use alovira::{Color, Icon, Rect, Response, TextStyle, Ui, Vec2};
use plumora_look::{button, layout, layout_line, told};

use crate::lay::Lay;

const WORD: TextStyle = TextStyle::new(14.0).max_lines(1);

/// A button with nothing but a drawing. One that cannot be used now is still there, so that nothing jumps.
pub fn sign(ui: &mut Ui, place: Rect, icon: Icon, text: &str, (is_on, can): (bool, bool)) -> Response {
    let mut response = ui.reachable(can, |ui| button(ui, ("sign", text), place, is_on));
    let ink = if can { ui.surface.text() } else { ui.surface.secondary().fade(0.5) };
    ui.painter().icon(place.center(), 18.0, icon, ink);
    told(ui, &response, place, text);
    response.clicked &= can;
    response
}

/// How wide a button with this word is.
pub fn wide_of(ui: &mut Ui, text: &str) -> f32 {
    (layout(ui, text, &WORD, None).size.x + 32.0).ceil().max(76.0)
}

/// The `main` one is what somebody is here for.
pub fn word(ui: &mut Ui, place: Rect, text: &str, is_main: bool) -> bool {
    let (color, ink) =
        if is_main { (ui.ctx.theme.accent, Color::WHITE) } else { (ui.surface.fill(), ui.surface.text()) };
    ui.painter().fill(place, 12.0, color);
    let response = button(ui, ("word", text), place, false);
    told(ui, &response, place, text);
    let line = layout_line(ui, text, &WORD, place.width() - 12.0);
    let at = place.center() - line.size * 0.5;
    ui.painter().text(Vec2::new(at.x.round(), at.y.round()), &line, ink);
    response.clicked
}

/// A line of text that begins so far from the start, in the middle of the height. Says how wide it is.
pub fn write(ui: &mut Ui, lay: Lay, (from, most): (f32, f32), text: &str, style: &TextStyle, ink: Color) -> f32 {
    if most < 8.0 || text.is_empty() {
        return 0.0;
    }
    let line = layout_line(ui, text, &style.max_lines(1), most);
    ui.painter().text(lay.text(from, line.size), &line, ink);
    line.size.x
}

/// The same, but it ends so far before the end.
pub fn write_end(ui: &mut Ui, lay: Lay, (from, most): (f32, f32), text: &str, style: &TextStyle, ink: Color) -> f32 {
    if most < 8.0 || text.is_empty() {
        return 0.0;
    }
    let line = layout_line(ui, text, &style.max_lines(1), most);
    let wide = line.size.x;
    ui.painter().text(lay.text(lay.wide() - from - wide, line.size), &line, ink);
    wide
}

/// Of a file, for people. Small ones are counted exactly.
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0..1000 => format!("{bytes} B"),
        1000..999_500 => format!("{} KB", (bytes as f64 / 1e3).round()),
        _ => plumora_files::shown(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::size_text;

    #[test]
    fn small_sizes_are_shown_too() {
        assert_eq!([0, 999, 1499, 999_499].map(size_text), ["0 B", "999 B", "1 KB", "999 KB"]);
        assert!(size_text(2_000_000).ends_with("MB"));
    }
}
