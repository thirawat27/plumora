//! Menus: a few things to choose from, beside what was clicked.

use alovira::input::Key;
use alovira::text::TextLayout;
use alovira::{Rect, TextStyle, Ui, Vec2, rect, vec2};
use plumora_surface::{Layer, Look, Side};

use crate::parts::{button, panel};
use crate::pictures::{Icon, show_icon};
use crate::stage::Popup;
use crate::text::layout;

const TEXT: TextStyle = TextStyle::new(14.0).max_lines(1);
const LEAST: f32 = 170.0;
const LONGEST: f32 = 300.0;
const ROW: f32 = 34.0;
/// Of a line between two groups.
const GROUP: f32 = 9.0;
const ICON: f32 = 20.0;
/// Between the panel and its rows.
const PADDING: f32 = 6.0;
/// Between a row and what is in it.
const INNER: f32 = 10.0;
/// Around the panel, for its shadow.
const MARGIN: f32 = 8.0;
const CORNERS: f32 = 16.0;

/// One line of a menu. `T` is what the program does when it is chosen.
pub enum Item<T> {
    Choice {
        text: String,
        icon: Option<Icon>,
        does: T,
    },
    /// Between two groups.
    Line,
}

impl<T> Item<T> {
    pub fn choice(text: impl Into<String>, does: T) -> Self {
        Self::Choice { text: text.into(), icon: None, does }
    }

    fn high(&self) -> f32 {
        match self {
            Self::Choice { .. } => ROW,
            Self::Line => GROUP,
        }
    }
}

pub struct Menu<T> {
    popup: Popup,
    items: Vec<Item<T>>,
    /// The texts begin beside the icons, if there are any.
    has_icons: bool,
    /// The number of the item to which the keys have gone.
    marked: Option<usize>,
    /// Where the pointer was then. It takes the mark back when it moves.
    pointer: Option<Vec2>,
}

/// What has become of a menu. The program closes it, unless it is still open.
pub enum Answer<T> {
    Open,
    Closed,
    Chosen(T),
}

impl<T: Clone> Menu<T> {
    /// Has to come right after a click. `around` is what it must not cover.
    pub fn new(ui: &mut Ui, (on, side): (&Layer, Side), around: Rect, items: Vec<Item<T>>) -> Self {
        let has_icons = items.iter().any(|item| matches!(item, Item::Choice { icon: Some(_), .. }));
        let mut wide = LEAST;
        for item in &items {
            if let Item::Choice { text, .. } = item {
                wide = wide.max(line(ui, text).size.x + 2.0 * INNER + before(has_icons));
            }
        }
        let high: f32 = items.iter().map(Item::high).sum();
        let around_all = 2.0 * (PADDING + MARGIN);
        let size = ((wide + around_all).ceil() as u32, (high + around_all).ceil() as u32);
        let popup = Popup { on: on.clone(), around, side, size, takes_clicks: true };
        Self { popup, items, has_icons, marked: None, pointer: None }
    }

    pub fn popup(&self) -> Popup {
        self.popup.clone()
    }

    pub fn draw(&mut self, ui: &mut Ui, is_from_right: bool) -> (Look, Answer<T>) {
        let mut answer = self.follow_keys(ui);
        let ground = ui.area().shrink(MARGIN);
        panel(ui, ground, CORNERS);
        let inner = ground.shrink(PADDING);
        let mut top = inner.min.y;
        for (number, item) in self.items.iter().enumerate() {
            let row = rect(inner.min.x, top, inner.width(), item.high());
            top += item.high();
            let Item::Choice { text, icon, does } = item else {
                let (middle, color) = (row.center().y.round(), ui.surface.separator());
                ui.painter().line(vec2(row.min.x + INNER, middle), vec2(row.max.x - INNER, middle), 1.0, color);
                continue;
            };
            if button(ui, ("choice", number), row, self.marked == Some(number)).clicked {
                answer = Answer::Chosen(does.clone());
            }
            let place = |left: f32, wide: f32| {
                if is_from_right { row.max.x - INNER - left - wide } else { row.min.x + INNER + left }
            };
            if let Some(icon) = icon {
                show_icon(ui, rect(place(0.0, ICON), row.center().y - ICON / 2.0, ICON, ICON), icon);
            }
            let (text, color) = (line(ui, text), ui.surface.text());
            let left = place(before(self.has_icons), text.size.x);
            ui.painter().text(vec2(left.round(), (row.center().y - text.size.y / 2.0).round()), &text, color);
        }
        let ground = crate::tips::area(ground).rounded(CORNERS as i32);
        (Look { input: None, blurred: ground }, answer)
    }

    fn follow_keys(&mut self, ui: &mut Ui) -> Answer<T> {
        let input = &mut ui.ctx.input;
        if input.pointer != self.pointer {
            (self.pointer, self.marked) = (input.pointer, None);
        }
        let (down, up) = (input.take_key(Key::Down), input.take_key(Key::Up));
        let (home, end) = (input.take_key(Key::Home), input.take_key(Key::End));
        let does = [Key::Enter, Key::Space].map(|key| input.take_key(key)).contains(&true);
        if input.take_key(Key::Escape) {
            return Answer::Closed;
        }
        let choices = self.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Choice { .. }));
        let choices: Vec<usize> = choices.map(|(number, _)| number).collect();
        if down || up || home || end {
            self.marked = go(&choices, self.marked.filter(|_| !home && !end), down || home);
        }
        match self.marked.and_then(|number| self.items.get(number)) {
            Some(Item::Choice { does: what, .. }) if does => Answer::Chosen(what.clone()),
            _ => Answer::Open,
        }
    }
}

/// The next one of the choices, or the one before it. After the last one comes the first.
fn go(choices: &[usize], from: Option<usize>, is_forward: bool) -> Option<usize> {
    let count = choices.len();
    let at = from.and_then(|from| choices.iter().position(|number| *number == from));
    let next = match (at, is_forward) {
        (None, true) => 0,
        (None, false) => count.checked_sub(1)?,
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
    };
    choices.get(next).copied()
}

/// How far a text stands from the beginning of its row.
fn before(has_icons: bool) -> f32 {
    if has_icons { ICON + INNER } else { 0.0 }
}

fn line(ui: &mut Ui, text: &str) -> std::sync::Arc<TextLayout> {
    layout(ui, text, &TEXT, Some(LONGEST))
}

#[cfg(test)]
mod tests {
    use super::go;

    #[test]
    fn keys_go_around_and_leave_lines_out() {
        let choices = [0, 2, 3];
        assert_eq!((go(&choices, None, true), go(&choices, None, false)), (Some(0), Some(3)));
        assert_eq!((go(&choices, Some(0), true), go(&choices, Some(2), false)), (Some(2), Some(0)));
        assert_eq!((go(&choices, Some(3), true), go(&choices, Some(0), false)), (Some(0), Some(3)));
        assert_eq!((go(&[], None, true), go(&[], None, false)), (None, None));
    }
}
