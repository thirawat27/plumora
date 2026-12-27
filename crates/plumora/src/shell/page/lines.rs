//! Texts of more than one line.

use super::*;

impl Shell {
    /// Writes a text from above to below, and says where it ends. Without a color it only measures. `side` is
    /// as in `write`; without one it is where the language starts.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lines(
        &self,
        ui: &mut Ui,
        place: Rect,
        mut top: f32,
        width: f32,
        text: &str,
        style: TextStyle,
        color: Option<Color>,
        side: Option<f32>,
    ) -> f32 {
        let side = side.unwrap_or(if self.language.starts_right() { 1.0 } else { 0.0 });
        if color.is_some() {
            // All of it, also what does not fit.
            told::tell_text(ui, rect(place.min.x, top + 1.0, width, style.size), text, &style);
        }
        for line in text.lines() {
            if line.trim().is_empty() {
                top += style.size * 0.6;
                continue;
            }
            let line = with_its_number(line);
            let mut layout = ui.ctx.text.layout(&line, &style, None);
            if layout.size.x > width {
                layout = ui.ctx.text.layout(&line, &style, Some(width));
            }
            if let Some(color) = color {
                // Each line for itself, because each has a width of its own.
                let end = layout.lines.last().map_or(0, |last| last.end);
                for part in &layout.lines {
                    let text = with_its_number(line.get(part.start..part.end).unwrap_or_default().trim_end());
                    // What does not fit into the last line is not simply gone.
                    let is_cut = part.end == end && end < line.trim_end().len();
                    let text = if is_cut { format!("{text}\u{2026}") } else { text.to_string() };
                    let own = ui.ctx.text.layout(&text, &style, None);
                    let left = place.min.x + (width - own.size.x) * side;
                    ui.painter().text(vec2(left, top + part.rect.min.y), &own, color);
                }
            }
            top += layout.size.y + 2.0;
        }
        top
    }
}
