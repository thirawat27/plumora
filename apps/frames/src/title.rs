//! A title as docs/screenshots/tiled.png shows it. All lengths are in points.

use std::ops::Range;

use alovira::{Color, Rect, TextStyle, Ui, rect, vec2};
use plumora_look::surface::{FrameButton, FrameStyle};
use plumora_look::{Picture, TitleColors, show_picture, title_colors};

pub const HEIGHT: u32 = 36;
/// At both ends.
const PADDING: u32 = 8;
const BUTTON: u32 = 30;
const BUTTON_HEIGHT: f32 = 26.0;
const BETWEEN: u32 = 2;
const ROUND: f32 = 8.0;
const ICON: f32 = 21.0;

/// The pieces at the ends of the window: the icon, and the buttons.
pub const LEFT: u32 = PADDING + BUTTON + BETWEEN;
pub const RIGHT: u32 = 3 * (BUTTON + BETWEEN) + PADDING;
pub const BUTTONS: [FrameButton; 3] = [FrameButton::Hide, FrameButton::Fill, FrameButton::Close];

pub const NAME: TextStyle = TextStyle::new(13.0).max_lines(1);

/// How much a button is lit that the pointer is on, without holding it down.
const POINTED: f32 = 0.7;

/// Below the sign of the button that closes, while the pointer is on it.
const CLOSE: Color = Color::hex(0xE5484D);

/// All that a picture depends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub name: String,
    pub name_width: u32,
    pub picture: Picture,
    pub active: bool,
    pub filled: bool,
    pub scale: f32,
    pub pointed: Option<(FrameButton, bool)>,
    pub lights: [f32; BUTTONS.len()],
}

pub fn style(dark: bool) -> FrameStyle {
    let TitleColors { ground, line, .. } = title_colors(dark);
    let plain = |color: Color| {
        let part = |part: f32| (part * 255.0).round() as u32;
        part(color.r) << 16 | part(color.g) << 8 | part(color.b)
    };
    FrameStyle { height: HEIGHT, ground: plain(ground), line: plain(line) }
}

/// How much each button is lit in the end.
pub fn lights(pointed: Option<(FrameButton, bool)>) -> [f32; BUTTONS.len()] {
    BUTTONS.map(|button| match pointed {
        Some((it, true)) if it == button => 1.0,
        Some((it, false)) if it == button => POINTED,
        _ => 0.0,
    })
}

impl Title {
    /// Where the buttons can be hit. The gaps belong to them, and so does the end of the window.
    pub fn buttons(&self) -> [(FrameButton, Range<u32>); BUTTONS.len()] {
        let begin = LEFT + self.name_width;
        let mut left = begin;
        BUTTONS.map(|button| {
            let end = if button == FrameButton::Close { begin + RIGHT } else { left + BUTTON + BETWEEN };
            let place = left..end;
            left = end;
            (button, place)
        })
    }

    pub fn show(&self, ui: &mut Ui, dark: bool) {
        let colors = title_colors(dark);
        let color = if self.active { colors.text } else { colors.quiet };
        let middle = HEIGHT as f32 / 2.0;
        let icon = vec2((PADDING + BUTTON / 2) as f32, middle);
        show_picture(ui, Rect::from_center_size(icon, vec2(ICON, ICON)), self.picture);

        let name = ui.layout_text(&self.name, &NAME, Some(self.name_width as f32));
        ui.painter().text(vec2(LEFT as f32, (middle - name.size.y / 2.0).round()), &name, color);

        let mut left = (LEFT + self.name_width) as f32;
        for (button, light) in BUTTONS.into_iter().zip(self.lights) {
            let place = rect(left, middle - BUTTON_HEIGHT / 2.0, BUTTON as f32, BUTTON_HEIGHT);
            let (ground, sign) = match button {
                FrameButton::Close => {
                    let held = (light - POINTED).max(0.0);
                    let ground = CLOSE.lerp(Color::BLACK, held).fade((light / POINTED).min(1.0));
                    (ground, color.lerp(Color::WHITE, (light / POINTED).min(1.0)))
                }
                _ => ((if dark { Color::WHITE } else { Color::BLACK }).fade(0.16 * light), color),
            };
            ui.painter().fill(place, ROUND, ground);
            self.show_sign(ui, button, place, sign);
            left += (BUTTON + BETWEEN) as f32;
        }
    }

    fn show_sign(&self, ui: &mut Ui, button: FrameButton, place: Rect, color: Color) {
        const THICK: f32 = 1.75;
        /// From the middle to the end of a sign.
        const HALF: f32 = 5.25;
        let middle = place.center();
        let mut painter = ui.painter();
        match button {
            FrameButton::Hide => {
                painter.fill(Rect::from_center_size(middle, vec2(2.0 * HALF, THICK)), THICK / 2.0, color);
            }
            FrameButton::Fill if self.filled => {
                // One window before another: it goes back to its own size.
                let size = vec2(2.0 * HALF - 2.0, 2.0 * HALF - 2.0);
                let front = Rect::from_center_size(middle + vec2(-1.25, 1.25), size);
                painter.stroke(front, 2.0, THICK, color);
                let (top, right) = (middle.y - HALF + 0.75, middle.x + HALF - 0.75);
                painter.line(vec2(front.min.x + 3.5, top), vec2(right - 0.5, top), THICK - 0.25, color);
                painter.line(vec2(right, top + 0.5), vec2(right, front.max.y - 3.5), THICK - 0.25, color);
            }
            FrameButton::Fill => {
                painter.stroke(Rect::from_center_size(middle, vec2(2.0 * HALF, 2.0 * HALF)), 2.0, THICK, color);
            }
            FrameButton::Close => {
                let far = HALF - THICK / 2.0;
                painter.line(middle + vec2(-far, -far), middle + vec2(far, far), THICK, color);
                painter.line(middle + vec2(far, -far), middle + vec2(-far, far), THICK, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LEFT, RIGHT, Title, lights, style};
    use crate::programs::picture_of;
    use plumora_look::surface::FrameButton;

    #[test]
    fn the_buttons_leave_no_gap() {
        let title = Title {
            name: "name".to_string(),
            name_width: 50,
            picture: picture_of(""),
            active: true,
            filled: false,
            scale: 1.0,
            pointed: None,
            lights: [0.0; 3],
        };
        let [hide, fill, close] = title.buttons().map(|(_, place)| place);
        assert_eq!((hide.start, close.end), (LEFT + 50, LEFT + 50 + RIGHT));
        assert_eq!((hide.end, fill.end), (fill.start, close.start));
    }

    #[test]
    fn only_the_button_below_the_pointer_is_lit() {
        assert_eq!(lights(None), [0.0; 3]);
        assert_eq!(lights(Some((FrameButton::Close, true))), [0.0, 0.0, 1.0]);
        assert!(lights(Some((FrameButton::Hide, false)))[0] < 1.0);
    }

    #[test]
    fn the_window_manager_hears_the_colors_of_the_plan() {
        assert_eq!((style(false).ground, style(false).line), (0xF0F0F3, 0xDCDCE3));
        assert_eq!((style(true).ground, style(true).line), (0x42434E, 0x565866));
    }
}
