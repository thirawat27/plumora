//! The bar below the picture: what somebody draws with, and where the picture goes.

use std::ops::Range;

use alovira::access::{AccessNode, Role};
use alovira::input::{Input, Key};
use alovira::{Color, Corners, Icon, Rect, Response, Sense, TextStyle, Ui, Vec2, Weight, icons, rect, vec2};
use plumora_look::words::to_say;
use plumora_look::{Desktop, button, layout, panel};

use crate::frame::parts;
use crate::marks::Shape;

pub const ONE: f32 = 36.0;
pub const PAD: f32 = 6.0;
pub const BETWEEN: f32 = 2.0;
/// Around the line between two groups.
const GAP: f32 = 11.0;
const DOT: f32 = 24.0;
pub const HIGH: f32 = ONE + 2.0 * PAD;
/// From one line to the next, where the screen is too narrow for one.
const LINE: f32 = ONE + 4.0;
pub const CORNERS: f32 = 18.0;
const WORD: TextStyle = TextStyle::new(13.0).weight(Weight::Medium).max_lines(1);
const TIP: TextStyle = TextStyle::new(12.5).max_lines(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Moves the part and its edges.
    #[default]
    Choose,
    Pen,
    Line,
    Arrow,
    Box,
    Marker,
    Text,
    Hide,
    Ellipse,
    /// Shows where the pointer is, and draws nothing.
    Light,
}

impl Tool {
    /// What begins here, if it does not need more than that.
    pub fn shape(self, at: Vec2) -> Option<Shape> {
        Some(match self {
            Self::Pen => Shape::Pen(vec![at]),
            Self::Line => Shape::Line(at, at),
            Self::Arrow => Shape::Arrow(at, at),
            Self::Box => Shape::Box(at, at),
            Self::Ellipse => Shape::Ellipse(at, at),
            Self::Marker => Shape::Marker(at, at),
            Self::Choose | Self::Text | Self::Hide | Self::Light => return None,
        })
    }
}

/// The key of each is its number here.
pub const TOOLS: [(Tool, Icon, &str); 8] = [
    (Tool::Choose, icons::CROP, to_say("Change the part")),
    (Tool::Pen, icons::PEN, to_say("Pen")),
    (Tool::Line, icons::MINUS, to_say("Line")),
    (Tool::Arrow, icons::ARROW_UP_RIGHT, to_say("Arrow")),
    (Tool::Box, icons::SQUARE, to_say("Box")),
    (Tool::Marker, icons::HIGHLIGHTER, to_say("Marker")),
    (Tool::Text, icons::TEXT, to_say("Text")),
    (Tool::Hide, icons::EYE_OFF, to_say("Make illegible")),
];

/// The tool whose number somebody has pressed. `number` is what stands on the key, where the layout writes something else.
pub fn by_number(tools: &[(Tool, Icon, &str)], input: &mut Input, number: Option<u8>) -> Option<Tool> {
    let written = ('1'..='9').zip(1..).filter(|(sign, _)| input.take_key(Key::Char(*sign))).map(|(_, number)| number);
    let number: u8 = written.last().or(number)?;
    tools.get(usize::from(number).checked_sub(1)?).map(|(tool, ..)| *tool)
}

/// The first color is that of the desktop.
pub const COLORS: [Option<[u8; 3]>; 6] = [
    None,
    Some([0xE5, 0x38, 0x3B]),
    Some([0xFF, 0xC4, 0x00]),
    Some([0x1E, 0xA8, 0x5A]),
    Some([0x16; 3]),
    Some([255; 3]),
];

/// Red, green and blue of the color with this number.
pub fn ink(color: usize, accent: Color) -> [u8; 3] {
    COLORS.get(color).copied().flatten().unwrap_or_else(|| parts(accent))
}

const COLOR_NAMES: [&str; 6] = [
    to_say("Color of the desktop"),
    to_say("Red"),
    to_say("Yellow"),
    to_say("Green"),
    to_say("Black"),
    to_say("White"),
];

/// How thick the lines are, in points.
pub const THICK: [f32; 3] = [2.5, 4.5, 8.0];
const THICK_NAMES: [&str; 3] = [to_say("Thin"), to_say("Middle"), to_say("Thick")];

/// So many seconds later.
const LATER: [u32; 3] = [3, 5, 10];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Tool(Tool),
    Color(usize),
    Thick(usize),
    Undo,
    Redo,
    Copy,
    Save,
    /// What Enter does.
    Finish,
    Leave,
    Part,
    Windows,
    Whole,
    Later(u32),
    /// A video instead of a picture.
    Film,
    Clear,
    /// The marks go away by themselves, or stay.
    Fade,
    /// The clicks go to the programs, or draw.
    Use,
    Fold,
    /// Nothing by itself: there somebody can take the bar.
    Move,
}

/// What is on the bar now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stand {
    pub tool: Tool,
    pub color: usize,
    pub thick: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Another program gets it, so there is no other way for it.
    pub is_asked: bool,
    /// It is a part of a screen that still looks like this.
    pub can_film: bool,
}

pub enum Look {
    Icon(Icon),
    Dot(Color),
    Thick(f32),
    Word(String),
    /// An icon with a word, for what somebody has to find at once.
    Both(Icon, String),
    /// Shows that the bar can be moved.
    Grip,
}

pub struct Item {
    pub does: Does,
    pub look: Look,
    pub name: String,
    pub is_on: bool,
    pub is_off: bool,
    /// It is what most people want.
    pub is_first: bool,
}

/// With lines between the groups.
pub struct Bar(pub Vec<Vec<Item>>);

pub fn item(does: Does, look: Look, name: &str) -> Item {
    Item { does, look, name: name.to_string(), is_on: false, is_off: false, is_first: false }
}

/// A button with an icon that a key does as well.
pub fn with_keys(desktop: &Desktop, does: Does, icon: Icon, name: &str, keys: &str) -> Item {
    item(does, Look::Icon(icon), &format!("{} (\u{2066}{keys}\u{2069})", desktop.words.say(name)))
}

impl Bar {
    /// For choosing what is on the picture. `is_part` says that it is not a window.
    pub fn choosing(desktop: &Desktop, is_part: bool, is_asked: bool) -> Self {
        let words = &desktop.words;
        let both = |does, icon, name| item(does, Look::Both(icon, words.say(name).to_string()), "");
        let ways = vec![
            Item { is_on: is_part, ..both(Does::Part, icons::CROP, to_say("Part")) },
            Item { is_on: !is_part, ..both(Does::Windows, icons::WINDOW, to_say("Window")) },
            both(Does::Whole, icons::DISPLAY, to_say("Whole screen")),
        ];
        let later = LATER.map(|seconds| {
            let seconds_said = seconds.to_string();
            let short = words.fill("{count} s", &[("count", &seconds_said)]);
            item(
                Does::Later(seconds),
                Look::Word(short),
                &words.fill("In {count} seconds", &[("count", &seconds_said)]),
            )
        });
        let leave = vec![item(Does::Leave, Look::Icon(Icon::Close), words.say("Cancel"))];
        Self(if is_asked {
            vec![ways, leave]
        } else {
            vec![ways, later.into(), vec![both(Does::Film, icons::VIDEO, to_say("Record"))], leave]
        })
    }

    /// For drawing on it.
    pub fn drawing(desktop: &Desktop, accent: Color, stand: Stand) -> Self {
        let icon = |does, icon, name, keys| with_keys(desktop, does, icon, name, keys);
        let mut ends = vec![icon(Does::Leave, Icon::Close, to_say("Cancel"), "Esc")];
        if !stand.is_asked {
            if stand.can_film {
                ends.push(item(Does::Film, Look::Icon(icons::VIDEO), desktop.words.say("Record this part")));
            }
            ends.push(icon(Does::Copy, icons::COPY, to_say("Copy"), "Ctrl+C"));
            ends.push(icon(Does::Save, icons::SAVE, to_say("Save"), "Ctrl+S"));
        }
        ends.push(Item { is_first: true, ..icon(Does::Finish, icons::CHECK, to_say("Done"), "Enter") });
        let mut all = Self::tools(desktop, &TOOLS, accent, stand);
        all.push(ends);
        Self(all)
    }

    /// What somebody draws with, and the way back.
    pub fn tools(desktop: &Desktop, tools: &[(Tool, Icon, &str)], accent: Color, stand: Stand) -> Vec<Vec<Item>> {
        let words = &desktop.words;
        let tools = tools.iter().zip(1..).map(|((tool, icon, name), number)| Item {
            is_on: *tool == stand.tool,
            ..item(Does::Tool(*tool), Look::Icon(*icon), &format!("{} ({number})", words.say(name)))
        });
        let colors = COLORS.iter().zip(COLOR_NAMES).enumerate().map(|(number, (is, name))| Item {
            is_on: number == stand.color,
            ..item(Does::Color(number), Look::Dot(is.map_or(accent, crate::draw::color)), words.say(name))
        });
        let thick = (THICK.iter().zip(THICK_NAMES).enumerate()).map(|(number, (thick, name))| Item {
            is_on: number == stand.thick,
            ..item(Does::Thick(number), Look::Thick(*thick), words.say(name))
        });
        let icon = |does, icon, name, keys| with_keys(desktop, does, icon, name, keys);
        let back = vec![
            Item { is_off: !stand.can_undo, ..icon(Does::Undo, icons::UNDO, to_say("Undo"), "Ctrl+Z") },
            Item { is_off: !stand.can_redo, ..icon(Does::Redo, icons::REDO, to_say("Redo"), "Ctrl+Y") },
        ];
        vec![tools.collect(), colors.collect(), thick.collect(), back]
    }

    fn width_of(ui: &mut Ui, item: &Item) -> f32 {
        match &item.look {
            Look::Dot(_) | Look::Thick(_) => DOT,
            Look::Icon(_) => ONE,
            Look::Grip => 16.0,
            Look::Word(word) => layout(ui, word, &WORD, None).size.x + 16.0,
            Look::Both(_, word) => layout(ui, word, &WORD, None).size.x + 46.0,
        }
    }

    /// How much of a line each group takes, with the line before it.
    fn widths(&self, ui: &mut Ui) -> Vec<f32> {
        let own = |group: &Vec<Item>| {
            let own: f32 = group.iter().map(|item| Self::width_of(ui, item) + BETWEEN).sum();
            own - BETWEEN + GAP
        };
        self.0.iter().map(own).collect()
    }

    /// As large as it has to be, and not wider than `room`. Then it has more than one line.
    pub fn size(&self, ui: &mut Ui, room: f32) -> Vec2 {
        let widths = self.widths(ui);
        let lines = lines(&widths, room);
        vec2(longest(&widths, &lines).ceil(), HIGH + lines.len().saturating_sub(1) as f32 * LINE)
    }

    /// Says what somebody has clicked.
    pub fn show(&self, ui: &mut Ui, place: Rect, desktop: &Desktop) -> Option<Does> {
        self.show_on(ui, place, desktop, Sense::Hover).0
    }

    /// The same, and what happens to the bar itself beside its buttons.
    pub fn show_on(&self, ui: &mut Ui, place: Rect, desktop: &Desktop, sense: Sense) -> (Option<Does>, Response) {
        panel(ui, place, CORNERS);
        // So that nothing is drawn below it.
        let id = ui.name("bar");
        let ground = ui.interact(id, place, sense);
        let (mut does, mut from, mut top) = (None, PAD, place.min.y);
        let widths = self.widths(ui);
        let lines = lines(&widths, place.width());
        let is_mirrored = desktop.words.is_from_right();
        let quiet = ui.surface.secondary();
        let mut tip = None;
        for (number, group) in self.0.iter().enumerate() {
            if number > 0 && lines.iter().any(|line| line.start == number) {
                (from, top) = (PAD, top + LINE);
            } else if number > 0 {
                let x = from - BETWEEN + 0.5 * GAP;
                let x = if is_mirrored { place.max.x - x } else { place.min.x + x };
                ui.painter().fill(rect(x.round(), top + 14.0, 1.0, HIGH - 28.0), 0.0, quiet.fade(0.35));
                from += GAP - BETWEEN;
            }
            // Where it ends stays at the end.
            if lines.len() > 1 && number + 1 == self.0.len() {
                from = place.width() - PAD - widths[number] + GAP;
            }
            for item in group {
                let wide = Self::width_of(ui, item);
                let left = if is_mirrored { place.max.x - from - wide } else { place.min.x + from };
                let at = rect(left, top + PAD, wide, ONE);
                from += wide + BETWEEN;
                if show_item(ui, at, item, is_mirrored, &mut tip) {
                    does = Some(item.does);
                }
            }
        }
        if let Some((at, name)) = tip {
            show_tip(ui, at, place, name);
        }
        (does, ground)
    }
}

/// Which groups are on which line, if none is longer than `room`. The lines are about as long as each other.
fn lines(widths: &[f32], room: f32) -> Vec<Range<usize>> {
    let fill = |room: f32| {
        let mut lines: Vec<Range<usize>> = Vec::new();
        for number in 0..widths.len() {
            match lines.last_mut() {
                Some(line) if long(widths, &(line.start..number + 1)) <= room => line.end = number + 1,
                _ => lines.push(number..number + 1),
            }
        }
        lines
    };
    let mut best = fill(room);
    // As narrow as that many lines can be.
    loop {
        let less = fill(longest(widths, &best) - 1.0);
        if less.len() > best.len() || longest(widths, &less) >= longest(widths, &best) {
            return best;
        }
        best = less;
    }
}

fn longest(widths: &[f32], lines: &[Range<usize>]) -> f32 {
    lines.iter().map(|line| long(widths, line)).fold(0.0, f32::max)
}

fn long(widths: &[f32], line: &Range<usize>) -> f32 {
    widths[line.clone()].iter().sum::<f32>() - GAP + 2.0 * PAD
}

fn show_item<'a>(ui: &mut Ui, at: Rect, item: &'a Item, mirrored: bool, tip: &mut Option<(Rect, &'a str)>) -> bool {
    if matches!(item.look, Look::Grip) {
        show_grip(ui, at.center());
        return false;
    }
    let accent = ui.ctx.theme.accent;
    if item.is_first {
        ui.painter().fill(at, Corners::Round(12.0), accent);
    }
    let is_round = matches!(item.look, Look::Dot(_));
    let response = button(ui, format!("{:?}", item.does), at, item.is_on && !is_round);
    let ink = if item.is_first { Color::WHITE } else { ui.surface.text() };
    let ink = if item.is_on && !is_round { accent } else { ink };
    let ink = if item.is_off { ink.fade(0.35) } else { ink };
    let middle = at.center();
    let word = |ui: &mut Ui, word: &str, x: f32| {
        let text = layout(ui, word, &WORD, None);
        let left = if mirrored { x - text.size.x } else { x };
        ui.painter().text(vec2(left.round(), (middle.y - 0.5 * text.size.y).round()), &text, ink);
    };
    match &item.look {
        Look::Icon(icon) => ui.painter().icon(middle, 20.0, *icon, ink),
        Look::Dot(color) => {
            let dot = Rect::from_center_size(middle, Vec2::splat(16.0));
            ui.painter().fill(dot, Corners::Capsule, *color);
            // White and black can be seen on both grounds.
            let line = ui.surface.text().fade(0.25);
            ui.painter().stroke(dot, Corners::Capsule, 1.0, line);
            if item.is_on {
                ui.painter().stroke(dot.expand(3.5), Corners::Capsule, 2.0, accent);
            }
        }
        Look::Thick(thick) => {
            let half = vec2(6.0, 0.0);
            ui.painter().line(middle - half, middle + half, thick.min(7.0), ink);
        }
        Look::Grip => {}
        Look::Word(text) => word(ui, text, if mirrored { at.max.x - 8.0 } else { at.min.x + 8.0 }),
        Look::Both(icon, text) => {
            let (icon_at, text_at) =
                if mirrored { (at.max.x - 20.0, at.max.x - 36.0) } else { (at.min.x + 20.0, at.min.x + 36.0) };
            ui.painter().icon(vec2(icon_at, middle.y), 18.0, *icon, ink);
            word(ui, text, text_at);
        }
    }
    let name = match &item.look {
        Look::Both(_, word) => word,
        _ => &item.name,
    };
    ui.describe(|| {
        let node = AccessNode::new(response.id, Role::Button, at, name).disabled(item.is_off);
        match item.does {
            Does::Tool(_) | Does::Color(_) | Does::Thick(_) => node.selected(item.is_on),
            Does::Fade => node.toggled(item.is_on),
            _ => node,
        }
    });
    if (response.hovered || response.focused) && !item.name.is_empty() {
        *tip = Some((at, &item.name));
    }
    response.clicked && !item.is_off
}

/// Three times two dots.
fn show_grip(ui: &mut Ui, middle: Vec2) {
    let ink = ui.surface.secondary();
    for (x, y) in [-2.5, 2.5].into_iter().flat_map(|x| [-5.0, 0.0, 5.0].map(|y| (x, y))) {
        let dot = Rect::from_center_size(middle + vec2(x, y), Vec2::splat(2.5));
        ui.painter().fill(dot, Corners::Capsule, ink);
    }
}

/// What a button is, over the bar.
pub fn show_tip(ui: &mut Ui, at: Rect, bar: Rect, name: &str) {
    let text = layout(ui, name, &TIP, None);
    let size = text.size + vec2(20.0, 12.0);
    let all = ui.area();
    let left = (at.center().x - 0.5 * size.x).clamp(8.0, (all.max.x - size.x - 8.0).max(8.0));
    let above = bar.min.y - size.y - 8.0;
    let top = if above > all.min.y + 4.0 { above } else { bar.max.y + 8.0 };
    let place = rect(left.round(), top.round(), size.x, size.y);
    panel(ui, place, 10.0);
    let ink = ui.surface.text();
    ui.painter().text(place.min + vec2(10.0, 6.0), &text, ink);
}

/// Where the bar has room: below the part, or above it, or on it.
pub fn beside(part: Rect, bar: Vec2, all: Rect) -> Rect {
    const AWAY: f32 = 12.0;
    let left = (part.center().x - 0.5 * bar.x).clamp(all.min.x + 8.0, (all.max.x - bar.x - 8.0).max(all.min.x + 8.0));
    let (below, above) = (part.max.y + AWAY, part.min.y - AWAY - bar.y);
    let top = if below + bar.y + 8.0 <= all.max.y {
        below
    } else if above >= all.min.y + 8.0 {
        above
    } else {
        all.max.y - bar.y - 24.0
    };
    rect(left.round(), top.round(), bar.x, bar.y)
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::{beside, lines};

    #[test]
    fn a_bar_that_is_too_long_gets_lines_of_about_the_same_length() {
        let widths = [300.0, 160.0, 90.0, 120.0, 80.0, 80.0];
        assert_eq!(lines(&widths, 900.0).len(), 1);
        assert_eq!(lines(&widths, 800.0), [0..2, 2..6]);
        assert_eq!(lines(&widths, 461.0), [0..2, 2..6]);
        assert_eq!(lines(&widths, 320.0), [0..1, 1..3, 3..6]);
        // What is measured and what is drawn have the same lines.
        for room in [320.0_f32, 461.0, 640.0, 900.0] {
            let all = lines(&widths, room);
            assert_eq!(lines(&widths, super::longest(&widths, &all).ceil()), all);
        }
        assert!(lines(&[], 100.0).is_empty());
    }

    #[test]
    fn the_bar_lies_where_there_is_room() {
        let (all, bar) = (rect(0.0, 0.0, 1000.0, 600.0), vec2(400.0, 50.0));
        assert_eq!(beside(rect(300.0, 100.0, 200.0, 100.0), bar, all), rect(200.0, 212.0, 400.0, 50.0));
        assert_eq!(beside(rect(0.0, 400.0, 200.0, 190.0), bar, all), rect(8.0, 338.0, 400.0, 50.0));
        assert_eq!(beside(all, bar, all), rect(300.0, 526.0, 400.0, 50.0));
    }
}
