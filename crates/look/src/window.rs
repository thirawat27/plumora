//! What is around the content of a window: its ground and its shadow, its buttons, and the edges that can be pulled.

use crate::told::told;
use alovira::{Color, Corners, Cursor, Icon, Id, Rect, ResponseExt, Sense, Ui, rect, vec2};
use plumora_settings::{Bar, Click, DOUBLE_CLICK, Hides, MIDDLE_CLICK, RIGHT_CLICK, Settings};
use plumora_surface::{Deed, Edges, FrameButton, Layer, Look, OwnWindow, SHADOW, Screen, Side};
use plumora_words::Words;

use crate::buttons::{BESIDE, BUTTON, Buttons};
use crate::parts::{area, panel_of};
use crate::theme::WINDOW;

/// Something that opens beside a place on a layer, or in a window.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    /// Nothing for the window.
    pub on: Option<Layer>,
    pub around: Rect,
    pub side: Side,
    pub size: (u32, u32),
    /// A click beside it closes it. That only works right after a click.
    pub takes_clicks: bool,
}

pub(crate) const CORNERS: f32 = 16.0;
/// So high is the part at the top by which it can be moved.
const TITLE: f32 = 62.0;
/// How far beside an edge it can be taken, and how long a corner is.
const REACH: f32 = 6.0;
const CORNER: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Close,
    Deed(Deed),
}

/// Its buttons with their names, and what clicks beside them do.
pub(crate) struct Title {
    buttons: Buttons,
    names: Vec<(FrameButton, String)>,
    double: Option<Deed>,
    middle: Option<Deed>,
    right: Option<Deed>,
}

impl Title {
    pub(crate) fn new(settings: &Settings, words: &Words, fills: bool) -> Self {
        let buttons = Buttons::of(settings, words);
        let name = |button| match button {
            FrameButton::Close => words.say("Close"),
            FrameButton::Fill if fills => words.say("As before"),
            FrameButton::Fill => words.say("Maximize"),
            FrameButton::Hide => words.say("Minimize"),
        };
        let deed = |setting| deed_of(settings.get(setting));
        Self {
            buttons,
            names: buttons.all().map(|button| (button, name(button).to_string())).collect(),
            double: deed(&DOUBLE_CLICK),
            middle: deed(&MIDDLE_CLICK),
            right: deed(&RIGHT_CLICK),
        }
    }
}

/// The window manager lets a window do only this with itself, and nothing happens for the rest.
fn deed_of(click: Click) -> Option<Deed> {
    match click {
        Click::Fill => Some(Deed::Fill),
        Click::Hide => Some(Deed::Hide),
        Click::Menu => Some(Deed::Menu(0, 0)),
        Click::Down | Click::Roll | Click::Lower | Click::Nothing => None,
    }
}

/// Draws the content into the window, and says what somebody wants to do with it. `is_middle` is whether the middle button
/// was pressed since the last picture.
pub(crate) fn framed(
    ui: &mut Ui,
    names: &Title,
    (fills, is_middle): (bool, bool),
    content: impl FnOnce(&mut Ui),
) -> (Look, Option<Wanted>) {
    let whole = ui.area();
    let ground = if fills { whole } else { whole.shrink(SHADOW as f32) };
    let corners = if fills { 0.0 } else { CORNERS };
    let mut wanted = None;
    let color = ui.ctx.theme.color(&WINDOW);
    if fills {
        ui.painter().fill(ground, 0.0, color);
    } else {
        panel_of(ui, ground, corners, color);
        wanted = edges(ui, ground);
    }
    // What the content has there comes later, and lies above it.
    let id = ui.name("title");
    let title = ui.interact(id, rect(ground.min.x, ground.min.y, ground.width(), TITLE), Sense::Drag);
    let deed = if title.double_clicked {
        names.double
    } else if title.secondary_clicked {
        names.right
    } else if is_middle && title.hovered {
        names.middle
    } else {
        None
    };
    if let Some(deed) = deed {
        // The menu opens at the pointer, counted from the corner of the window.
        let at = title.pointer.unwrap_or(ground.min) - ground.min;
        let deed = if let Deed::Menu(..) = deed { Deed::Menu(at.x.round() as i32, at.y.round() as i32) } else { deed };
        wanted = Some(Wanted::Deed(deed));
    } else if title.held && title.delta != vec2(0.0, 0.0) {
        wanted = Some(Wanted::Deed(Deed::Move));
    }
    let id = ui.name("content");
    ui.at(id, ground, content);
    let wanted = buttons(ui, ground, names).or(wanted);
    let input = if fills { ground } else { ground.expand(REACH) };
    (Look { input: Some(vec![area(input)]), blurred: Vec::new() }, wanted)
}

fn buttons(ui: &mut Ui, ground: Rect, title: &Title) -> Option<Wanted> {
    let mut wanted = None;
    for (number, (button, name)) in title.names.iter().enumerate() {
        let (icon, wants) = match button {
            FrameButton::Close => (Icon::Close, Wanted::Close),
            FrameButton::Fill => (Icon::Maximize, Wanted::Deed(Deed::Fill)),
            FrameButton::Hide => (Icon::Minus, Wanted::Deed(Deed::Hide)),
        };
        let away = BESIDE + number as f32 * BUTTON;
        let left = if title.buttons.is_left { ground.min.x + away } else { ground.max.x - away - BUTTON };
        let place = rect(left, ground.min.y + 15.0, BUTTON, BUTTON);
        let id: Id = ui.name(("button", number));
        let response = ui.interact(id, place, Sense::Click);
        told(ui, &response, place, name);
        let light = ui.ctx.animate(id.with("light"), f32::from(u8::from(response.hovered)), alovira::Motion::SMOOTH);
        let is_close = *button == FrameButton::Close;
        let color = if is_close { Color::hex(0xE0_44_4F) } else { ui.surface.fill() };
        ui.painter().fill(place.shrink(1.0), Corners::Capsule, color.fade(light));
        let ink = if is_close { ui.surface.text().lerp(Color::WHITE, light) } else { ui.surface.text() };
        ui.painter().icon(place.center(), if *button == FrameButton::Fill { 15.0 } else { 18.0 }, icon, ink);
        ui.focusable(&response);
        ui.focus_ring(id, place, 0.5 * BUTTON);
        if response.tooltip(ui, name).clicked {
            wanted = Some(wants);
        }
    }
    wanted
}

fn edges(ui: &mut Ui, ground: Rect) -> Option<Wanted> {
    let (min, max) = (ground.min, ground.max);
    let none = Edges::default();
    let (wide, high) = (ground.width(), ground.height());
    let corner = |x: f32, y: f32| Rect::from_center_size(vec2(x, y), vec2(CORNER, CORNER));
    let along = 2.0 * REACH;
    // The corners come last, and so lie above the edges.
    let all = [
        (rect(min.x, min.y - REACH, wide, REACH), Edges { top: true, ..none }, Cursor::ResizeVertical),
        (rect(min.x, max.y - REACH, wide, along), Edges { bottom: true, ..none }, Cursor::ResizeVertical),
        (rect(min.x - REACH, min.y, along, high), Edges { left: true, ..none }, Cursor::ResizeHorizontal),
        (rect(max.x - REACH, min.y, along, high), Edges { right: true, ..none }, Cursor::ResizeHorizontal),
        (corner(min.x, min.y), Edges { top: true, left: true, ..none }, Cursor::ResizeDiagonal),
        (corner(max.x, max.y), Edges { bottom: true, right: true, ..none }, Cursor::ResizeDiagonal),
        (corner(max.x, min.y), Edges { top: true, right: true, ..none }, Cursor::ResizeAntiDiagonal),
        (corner(min.x, max.y), Edges { bottom: true, left: true, ..none }, Cursor::ResizeAntiDiagonal),
    ];
    let mut wanted = None;
    for (number, (place, edges, cursor)) in all.into_iter().enumerate() {
        let id = ui.name(("edge", number));
        let response = ui.interact(id, place, Sense::Press);
        if response.hovered {
            ui.ctx.set_cursor(cursor);
        }
        if response.pressed || response.clicked {
            wanted = Some(Wanted::Deed(Deed::Pull(edges)));
        }
    }
    wanted
}

/// The screens without what the bars hide of a window. It opens in the middle of the whole screen, as such a bar keeps
/// no room for itself, so the same is taken away on the other side.
pub(crate) fn beside_bars(screens: &[Screen], bars: &[Bar]) -> Vec<Screen> {
    let deep = |screen: &Screen, is_upright: bool| {
        let bars = bars.iter().filter(|bar| bar.hides == Hides::Covered && bar.is_on(&screen.name));
        let sizes = bars.filter(|bar| bar.edge.is_upright() == is_upright).map(|bar| bar.size);
        u32::try_from(sizes.max().unwrap_or_default()).unwrap_or_default()
    };
    let free = |screen: &Screen| {
        let size = screen.size.map(|(wide, high)| {
            (wide.saturating_sub(2 * deep(screen, true)), high.saturating_sub(deep(screen, false)))
        });
        Screen { size, ..screen.clone() }
    };
    screens.iter().map(free).collect()
}

/// Nobody knows on which screen it opens, so it has to fit on the smallest one, with its title and beside a bar.
pub(crate) fn fitting(window: &OwnWindow, screens: &[Screen]) -> (u32, u32) {
    const BESIDE: (u32, u32) = (24, 100);
    let (mut size, least) = (window.size, window.least);
    for (wide, high) in screens.iter().filter_map(|screen| screen.size) {
        size.0 = size.0.min(wide.saturating_sub(BESIDE.0)).max(least.0);
        size.1 = size.1.min(high.saturating_sub(BESIDE.1)).max(least.1);
    }
    size
}

#[cfg(test)]
mod tests {
    use plumora_settings::{Bar, Edge, Hides};
    use plumora_surface::{OwnWindow, Screen, ScreenId};

    use super::{beside_bars, fitting};

    #[test]
    fn a_window_fits_on_the_smallest_screen() {
        let window = OwnWindow { program: "one", title: String::new(), size: (920, 620), least: (560, 360) };
        let screen = |size| Screen { id: ScreenId::default(), name: "DP-1".into(), size };
        let of =
            |sizes: &[Option<(u32, u32)>]| fitting(&window, &sizes.iter().copied().map(screen).collect::<Vec<_>>());
        assert_eq!(of(&[None]), (920, 620));
        assert_eq!(of(&[Some((1920, 1080))]), (920, 620));
        assert_eq!(of(&[Some((1920, 1080)), Some((800, 600))]), (776, 500));
        assert_eq!(of(&[Some((320, 240))]), (560, 360));
    }

    #[test]
    fn a_bar_hides_no_part_of_a_new_window() {
        let screens = [Screen { id: ScreenId::default(), name: "DP-1".into(), size: Some((1024, 600)) }];
        let free = |bar: Bar| beside_bars(&screens, &[bar])[0].size;
        assert_eq!(free(Bar::default()), Some((1024, 544)));
        assert_eq!(free(Bar { edge: Edge::Left, ..Bar::default() }), Some((912, 600)));
        // One that keeps room, that goes away, or that is on another screen hides nothing.
        assert_eq!(free(Bar { hides: Hides::Never, ..Bar::default() }), Some((1024, 600)));
        assert_eq!(free(Bar { hides: Hides::Unused, ..Bar::default() }), Some((1024, 600)));
        assert_eq!(free(Bar { screen: Some("DP-2".into()), ..Bar::default() }), Some((1024, 600)));
    }
}
