//! Settings for videos that go well together, beside each other. Whoever wants something else finds it below them.

use alovira::access::{AccessNode, Role};
use alovira::{Color, Icon, Rect, TextStyle, Ui, Weight, icons, rect, vec2};
use plumora_settings::VIDEO_STYLES;
use plumora_words::{Words, to_say};

use crate::parts::button;
use crate::text::layout_line;

/// How high they are.
pub const VIDEO_STYLES_HIGH: f32 = 104.0;
const GAP: f32 = 10.0;
const SIGN: f32 = 34.0;
const CORNERS: f32 = 14.0;
const NAME: TextStyle = TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1);
const NOTE: TextStyle = TextStyle::new(12.0).max_lines(1);

/// `now` is the rate, the quality and the size. Says which ones somebody has chosen instead.
pub fn video_styles(ui: &mut Ui, words: &Words, place: Rect, now: [i64; 3]) -> Option<[i64; 3]> {
    let names: [(Icon, &str); 4] = [
        (icons::VIDEO, to_say("Balanced")),
        (icons::SPARKLES, to_say("Sharp and smooth")),
        (icons::FEATHER, to_say("Small files")),
        (icons::SLIDERS, to_say("Your own")),
    ];
    let known = VIDEO_STYLES.iter().position(|style| *style == now);
    let long = (place.width() - 3.0 * GAP) / 4.0;
    let mut wanted = None;
    for (number, (icon, name)) in names.into_iter().enumerate() {
        let from = number as f32 * (long + GAP);
        let left = if words.is_from_right() { place.max.x - from - long } else { place.min.x + from };
        let at = rect(left, place.min.y, long, place.height());
        let is_chosen = number == known.unwrap_or(VIDEO_STYLES.len());
        let style = VIDEO_STYLES.get(number);
        let response = button(ui, ("style", number), at, is_chosen);
        let name = words.say(name);
        ui.describe(|| AccessNode::new(response.id, Role::Radio, at, name).toggled(is_chosen));
        let (accent, line) = (ui.ctx.theme.accent, ui.surface.text().fade(0.14));
        let (thick, color) = if is_chosen { (2.0, accent) } else { (1.0, line) };
        ui.painter().stroke(at, CORNERS, thick, color);

        let sign = Rect::from_center_size(vec2(at.center().x, at.min.y + 12.0 + 0.5 * SIGN), vec2(SIGN, SIGN));
        let (ground, ink) = if is_chosen { (accent, Color::WHITE) } else { (accent.fade(0.16), accent) };
        ui.painter().fill(sign, 10.0, ground);
        ui.painter().icon(sign.center(), 18.0, icon, ink);
        let [rate, quality, _] = style.copied().unwrap_or(now).map(|number| number.to_string());
        let note = if style.is_some() || is_chosen {
            words.fill(to_say("{rate} fps · {quality} %"), &[("rate", &rate), ("quality", &quality)])
        } else {
            words.say("Move the sliders").to_string()
        };
        let (ink, quiet) = (ui.surface.text(), ui.surface.secondary());
        for (top, text, style, ink) in [(52.0, name, &NAME, ink), (74.0, note.as_str(), &NOTE, quiet)] {
            let text = layout_line(ui, text, style, long - 12.0);
            ui.painter().text(vec2((at.center().x - 0.5 * text.size.x).round(), at.min.y + top), &text, ink);
        }
        if response.clicked && !is_chosen {
            wanted = wanted.or(style.copied());
        }
    }
    wanted
}
