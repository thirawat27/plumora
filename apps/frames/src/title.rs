//! A title as docs/screenshots/tiled.png shows it. All lengths are in points.

use std::ops::Range;

use alovira::{Color, Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_look::settings::Accent;
use plumora_look::surface::{FrameButton, FrameStyle};
use plumora_look::{Icon, TitleColors, layout, show_icon, title_colors};

pub const HEIGHT: u32 = 36;
/// At both ends.
const PADDING: u32 = 8;
const BUTTON: u32 = 30;
const BUTTON_HEIGHT: f32 = 26.0;
const BETWEEN: u32 = 2;
const ROUND: f32 = 8.0;
pub const ICON: f32 = 21.0;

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
    /// Of the name, or of all tabs together.
    pub name_width: u32,
    pub tabs: Vec<Tab>,
    pub own_tab: usize,
    pub pointed_tab: Option<usize>,
    pub icon: Icon,
    pub dark: bool,
    pub accent: Accent,
    pub active: bool,
    pub filled: bool,
    pub calls: bool,
    pub scale: f32,
    pub pointed: Option<(FrameButton, bool)>,
    pub lights: [f32; BUTTONS.len()],
}

/// One of the windows that share a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub name: String,
    pub icon: Icon,
    pub calls: bool,
}

/// A tab is never wider than this, and with more of them each one gets less.
const TAB: u32 = 220;
/// Between a tab and its picture, and between that and its name.
const TAB_PADDING: f32 = 9.0;
pub const TAB_ICON: f32 = 16.0;

/// Beside the tabs there is always a place to hold the whole window.
const HOLD: u32 = 36;

/// How wide so many tabs are together, on a title as wide as this.
pub fn tabs_width(count: usize, width: u32) -> u32 {
    width.saturating_sub(PADDING + HOLD + RIGHT).min(TAB * u32::try_from(count).unwrap_or(u32::MAX))
}

/// Of the dot on the picture of a window that calls.
const DOT: f32 = 8.0;

/// The icon of a program. A dot says that somebody should look at its window.
fn show_program(ui: &mut Ui, middle: Vec2, size: f32, icon: &Icon, calls: bool, colors: &TitleColors) {
    let place = Rect::from_center_size(middle, vec2(size, size));
    show_icon(ui, place, icon);
    if calls {
        let dot = Rect::from_center_size(vec2(place.max.x - 1.0, place.min.y + 1.0), vec2(DOT, DOT));
        ui.painter().fill(dot, DOT / 2.0, colors.accent);
    }
}

pub fn style(dark: bool) -> FrameStyle {
    let TitleColors { ground, line, .. } = title_colors(dark, Accent::Purple);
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
    /// The piece at the left end. Every tab has its own picture.
    pub fn left(&self) -> u32 {
        if self.tabs.is_empty() { LEFT } else { PADDING }
    }

    /// Where the buttons can be hit. The gaps belong to them, and so does the end of the window.
    pub fn buttons(&self) -> [(FrameButton, Range<u32>); BUTTONS.len()] {
        let begin = self.left() + self.name_width;
        let mut left = begin;
        BUTTONS.map(|button| {
            let end = if button == FrameButton::Close { begin + RIGHT } else { left + BUTTON + BETWEEN };
            let place = left..end;
            left = end;
            (button, place)
        })
    }

    /// Where the tabs can be hit. All of them are as wide as each other.
    pub fn tab_places(&self) -> Vec<Range<u32>> {
        let count = u32::try_from(self.tabs.len()).unwrap_or(u32::MAX);
        (0..count)
            .map(|at| PADDING + self.name_width * at / count..PADDING + self.name_width * (at + 1) / count)
            .collect()
    }

    fn show_tabs(&self, ui: &mut Ui) {
        let dark = self.dark;
        let colors = title_colors(dark, self.accent);
        let middle = HEIGHT as f32 / 2.0;
        for (at, (tab, place)) in self.tabs.iter().zip(self.tab_places()).enumerate() {
            let own = at == self.own_tab;
            let place = rect(
                place.start as f32,
                middle - BUTTON_HEIGHT / 2.0,
                place.len() as f32 - BETWEEN as f32,
                BUTTON_HEIGHT,
            );
            let light = if own { 0.10 } else { 0.06 * f32::from(u8::from(self.pointed_tab == Some(at))) };
            ui.painter().fill(place, ROUND, if dark { Color::WHITE } else { Color::BLACK }.fade(light));
            let mut left = place.min.x + TAB_PADDING;
            // A narrow one has only its picture, in its middle.
            let narrow = place.width() < 3.0 * TAB_PADDING + 2.0 * TAB_ICON;
            let icon = if narrow { place.center().x } else { left + TAB_ICON / 2.0 };
            show_program(ui, vec2(icon, middle), TAB_ICON, &tab.icon, tab.calls, &colors);
            left += TAB_ICON + TAB_PADDING - 2.0;
            if !narrow {
                let name = layout(ui, &tab.name, &NAME, Some(place.max.x - TAB_PADDING - left));
                let color = if own && self.active || tab.calls { colors.text } else { colors.quiet };
                ui.painter().text(vec2(left, (middle - name.size.y / 2.0).round()), &name, color);
            }
        }
    }

    pub fn show(&self, ui: &mut Ui) {
        let dark = self.dark;
        let colors = title_colors(dark, self.accent);
        let color = if self.active || self.calls { colors.text } else { colors.quiet };
        let middle = HEIGHT as f32 / 2.0;
        if self.tabs.is_empty() {
            let icon = vec2((PADDING + BUTTON / 2) as f32, middle);
            show_program(ui, icon, ICON, &self.icon, self.calls, &colors);
            let name = layout(ui, &self.name, &NAME, Some(self.name_width as f32));
            ui.painter().text(vec2(LEFT as f32, (middle - name.size.y / 2.0).round()), &name, color);
        } else {
            self.show_tabs(ui);
        }

        let mut left = (self.left() + self.name_width) as f32;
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
    use super::{LEFT, PADDING, RIGHT, Tab, Title, lights, style, tabs_width};
    use plumora_look::settings::Accent;
    use plumora_look::surface::FrameButton;
    use plumora_look::{Icon, PROGRAM};

    fn title() -> Title {
        Title {
            name: "name".to_string(),
            name_width: 50,
            tabs: Vec::new(),
            own_tab: 0,
            pointed_tab: None,
            icon: Icon::Drawing(PROGRAM),
            dark: false,
            accent: Accent::Purple,
            active: true,
            filled: false,
            calls: false,
            scale: 1.0,
            pointed: None,
            lights: [0.0; 3],
        }
    }

    #[test]
    fn tabs_share_the_room() {
        let tab = Tab { name: "name".to_string(), icon: Icon::Drawing(PROGRAM), calls: false };
        let title = Title { name_width: 100, tabs: vec![tab; 3], ..title() };
        assert_eq!(title.tab_places(), [PADDING..41, 41..74, 74..PADDING + 100]);
        assert_eq!((tabs_width(2, 1000), tabs_width(9, 1000), tabs_width(2, 50)), (440, 852, 0));
    }

    #[test]
    fn the_buttons_leave_no_gap() {
        let [hide, fill, close] = title().buttons().map(|(_, place)| place);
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
