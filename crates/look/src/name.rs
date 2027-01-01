//! The name of a file where there is not much room.

use std::sync::Arc;

use alovira::text::TextLayout;
use alovira::{Id, TextStyle, Ui};
use unicode_segmentation::UnicodeSegmentation;

use crate::text::layout;

/// A long name is cut in its middle, because its end says what it is. It comes as what stands before that end, and the end.
pub fn shortened(ui: &mut Ui, (stem, end): (&str, &str), style: &TextStyle, wide: f32) -> Arc<TextLayout> {
    let title = &[stem, end].concat();
    let whole = layout(ui, title, style, Some(wide));
    if !whole.is_shortened() {
        return whole;
    }
    let id = Id::new(("name", title, wide.to_bits(), style.size.to_bits(), style.max_lines));
    let known: Option<String> = ui.ctx.try_get(id);
    let text = known.unwrap_or_else(|| {
        let text = cut((stem, end), &mut |text| !layout(ui, text, style, Some(wide)).is_shortened());
        ui.ctx.set(id, text.clone());
        text
    });
    layout(ui, &text, style, Some(wide))
}

/// As much of the beginning as `fits`, and the last letters. Signs that belong together stay together.
fn cut((stem, end): (&str, &str), fits: &mut dyn FnMut(&str) -> bool) -> String {
    /// So many letters before the end of the name stay as well.
    const LAST: usize = 4;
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
        let of = |title: &str, most: usize| {
            let at = title.find(".tar").or(title.rfind('.')).unwrap_or(title.len());
            cut(title.split_at(at), &mut |text| text.graphemes(true).count() <= most)
        };
        assert_eq!(of("a very long name of a file 2026.pdf", 16), "a very…2026.pdf");
        assert_eq!(of("archive of everything.tar.gz", 18), "archiv…hing.tar.gz");
        assert_eq!(of("no end at all here", 9), "no e…here");
        // A letter keeps the signs above and below it.
        assert_eq!(of("ที่นี่ที่นี่ที่นี่ที่นี่", 7), "ที่นี่…ที่นี่ที่นี่");
        assert_eq!(of("長い名前の書類です完成版.docx", 13), "長い名…す完成版.docx");
        assert_eq!(of("short name.pdf", 1), "…name.pdf");
    }
}
