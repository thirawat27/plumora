//! The title of a window. All lengths are in points.

use std::ops::Range;

use alovira::{Color, Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_look::settings::Accent;
use plumora_look::surface::{FrameButton, FrameStyle};
use plumora_look::{Buttons, Icon, TitleColors, layout, show_icon, title_colors};

/// At both ends.
const PADDING: u32 = 8;
const BETWEEN: u32 = 2;
const ROUND: f32 = 8.0;
pub const ICON: f32 = 21.0;
/// Of the icon, as wide as a usual button.
const ICON_ROOM: u32 = 30;

/// How large everything is that somebody has to hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub height: u32,
    button: u32,
    button_height: u32,
}

impl Size {
    pub const USUAL: Self = Self { height: 36, button: 30, button_height: 26 };
    const FINGERS: Self = Self { height: 46, button: 44, button_height: 38 };

    pub fn of(is_tablet: bool) -> Self {
        if is_tablet { Self::FINGERS } else { Self::USUAL }
    }
}

/// All that there can be.
pub const BUTTONS: [FrameButton; 3] = [FrameButton::Hide, FrameButton::Fill, FrameButton::Close];

/// How wide the pieces at both ends of the window are. One has the buttons, and the icon is always on the left.
pub struct Ends {
    pub left: u32,
    pub right: u32,
}

impl Ends {
    /// Every tab has its own picture, and so the window has none.
    pub fn of(buttons: Buttons, has_tabs: bool, size: Size) -> Self {
        let wide = buttons_width(buttons, size) + PADDING;
        let icon = if has_tabs { 0 } else { ICON_ROOM + BETWEEN };
        if buttons.is_left {
            Self { left: wide + icon, right: PADDING }
        } else {
            Self { left: PADDING + icon, right: wide }
        }
    }
}

/// Beside each other, and without the room at the end of the window.
fn buttons_width(buttons: Buttons, size: Size) -> u32 {
    u32::try_from(buttons.all().count()).unwrap_or_default() * (size.button + BETWEEN)
}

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
    pub buttons: Buttons,
    pub size: Size,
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

/// How wide so many tabs are together, on a title as wide as this with such ends.
pub fn tabs_width(count: usize, width: u32, ends: u32) -> u32 {
    width.saturating_sub(HOLD + ends).min(TAB * u32::try_from(count).unwrap_or(u32::MAX))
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

pub fn style(dark: bool, size: Size) -> FrameStyle {
    let TitleColors { ground, line, .. } = title_colors(dark, Accent::Purple);
    let plain = |color: Color| {
        let part = |part: f32| (part * 255.0).round() as u32;
        part(color.r) << 16 | part(color.g) << 8 | part(color.b)
    };
    FrameStyle { height: size.height, ground: plain(ground), line: plain(line) }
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
    fn left(&self) -> u32 {
        Ends::of(self.buttons, !self.tabs.is_empty(), self.size).left
    }

    /// The buttons that are there from the left to the right, and where each of them begins.
    fn buttons(&self) -> Vec<(FrameButton, u32)> {
        let mut all: Vec<FrameButton> = self.buttons.all().collect();
        if !self.buttons.is_left {
            all.reverse();
        }
        let begin = if self.buttons.is_left { PADDING } else { self.left() + self.name_width };
        all.into_iter().zip((0..).map(|at| begin + at * (self.size.button + BETWEEN))).collect()
    }

    /// Where the buttons can be hit. The gaps belong to them, and so does the end of the window.
    pub fn button_places(&self) -> Vec<(FrameButton, Range<u32>)> {
        let place = |(button, left): (FrameButton, u32)| {
            let is_last = button == FrameButton::Close;
            let begin = if is_last && self.buttons.is_left { 0 } else { left };
            let end = left + self.size.button + BETWEEN + if is_last && !self.buttons.is_left { PADDING } else { 0 };
            (button, begin..end)
        };
        self.buttons().into_iter().map(place).collect()
    }

    /// Where the tabs can be hit. All of them are as wide as each other.
    pub fn tab_places(&self) -> Vec<Range<u32>> {
        let count = u32::try_from(self.tabs.len()).unwrap_or(u32::MAX);
        let begin = |at: u32| self.left() + self.name_width * at / count;
        (0..count).map(|at| begin(at)..begin(at + 1)).collect()
    }

    fn show_tabs(&self, ui: &mut Ui) {
        let dark = self.dark;
        let colors = title_colors(dark, self.accent);
        let middle = self.size.height as f32 / 2.0;
        for (at, (tab, place)) in self.tabs.iter().zip(self.tab_places()).enumerate() {
            let own = at == self.own_tab;
            let place = rect(
                place.start as f32,
                middle - self.size.button_height as f32 / 2.0,
                place.len() as f32 - BETWEEN as f32,
                self.size.button_height as f32,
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
        let middle = self.size.height as f32 / 2.0;
        if self.tabs.is_empty() {
            let left = self.left();
            let icon = vec2((left - BETWEEN - ICON_ROOM / 2) as f32, middle);
            show_program(ui, icon, ICON, &self.icon, self.calls, &colors);
            let name = layout(ui, &self.name, &NAME, Some(self.name_width as f32));
            ui.painter().text(vec2(left as f32, (middle - name.size.y / 2.0).round()), &name, color);
        } else {
            self.show_tabs(ui);
        }

        for (button, left) in self.buttons() {
            let light = BUTTONS.iter().zip(self.lights).find(|(it, _)| **it == button).map_or(0.0, |(_, light)| light);
            let place = rect(
                left as f32,
                middle - self.size.button_height as f32 / 2.0,
                self.size.button as f32,
                self.size.button_height as f32,
            );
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
    use super::{Ends, PADDING, Size, Tab, Title, lights, style, tabs_width};
    use plumora_look::settings::Accent;
    use plumora_look::surface::FrameButton;
    use plumora_look::{Buttons, Icon, PROGRAM};

    const ALL: Buttons = Buttons { is_left: false, hides: true, fills: true };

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
            buttons: ALL,
            size: Size::USUAL,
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
        let Ends { left, right } = Ends::of(ALL, true, Size::USUAL);
        let wide = |count, width| tabs_width(count, width, left + right);
        assert_eq!((wide(2, 1000), wide(9, 1000), wide(2, 50)), (440, 852, 0));
    }

    #[test]
    fn the_buttons_leave_no_gap() {
        let Ends { left, right } = Ends::of(ALL, false, Size::USUAL);
        let places: Vec<_> = title().button_places().into_iter().map(|(_, place)| place).collect();
        let [hide, fill, close] = &places[..] else { panic!("{places:?}") };
        assert_eq!((hide.start, close.end), (left + 50, left + 50 + right));
        assert_eq!((hide.end, fill.end), (fill.start, close.start));
    }

    #[test]
    fn the_buttons_can_be_at_the_other_end_and_fewer() {
        let buttons = Buttons { is_left: true, hides: true, fills: false };
        let title = Title { buttons, ..title() };
        let end = Ends::of(buttons, false, Size::USUAL);
        assert_eq!(title.button_places(), [(FrameButton::Close, 0..PADDING + 32), (FrameButton::Hide, 40..72)]);
        assert_eq!((end.left, end.right), (72 + 32, PADDING));
        let right = Title { buttons: Buttons { hides: false, fills: false, ..ALL }, ..title };
        assert_eq!(right.button_places(), [(FrameButton::Close, 40 + 50..40 + 50 + 32 + PADDING)]);
    }

    #[test]
    fn a_finger_has_more_to_hit() {
        let size = Size::of(true);
        let places = Title { size, ..title() }.button_places();
        assert!(places.iter().all(|(_, place)| place.len() >= 44), "{places:?}");
        assert!(style(false, size).height > style(false, Size::of(false)).height);
    }

    #[test]
    fn only_the_button_below_the_pointer_is_lit() {
        assert_eq!(lights(None), [0.0; 3]);
        assert_eq!(lights(Some((FrameButton::Close, true))), [0.0, 0.0, 1.0]);
        assert!(lights(Some((FrameButton::Hide, false)))[0] < 1.0);
    }

    #[test]
    fn the_window_manager_hears_the_colors_of_the_plan() {
        assert_eq!((style(false, Size::USUAL).ground, style(false, Size::USUAL).line), (0xF0F0F3, 0xDCDCE3));
        assert_eq!((style(true, Size::USUAL).ground, style(true, Size::USUAL).line), (0x42434E, 0x565866));
    }
}
