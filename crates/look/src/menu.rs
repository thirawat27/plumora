//! Menus: a few things to choose from, beside what was clicked.

use alovira::access::{AccessNode, Role};
use alovira::input::Key;
use alovira::text::TextLayout;
use alovira::{Color, Corners, Rect, Response, TextStyle, Ui, Vec2, rect, vec2};
use plumora_surface::{Layer, Look, Side};

use crate::parts::{button, panel};
use crate::pictures::{Icon, show_icon};
use crate::text::layout_line;
use crate::window::Popup;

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
/// All rows together. More of them can be reached by scrolling.
const HIGHEST: f32 = 480.0;

/// What stands before the text of a choice.
#[derive(Clone, Debug, PartialEq)]
pub enum Before {
    Icon(Icon),
    /// A drawing in the color of the text.
    Sign(alovira::Icon),
    /// Whether it is on.
    Check(bool),
    /// One of several, of which one is on.
    Radio(bool),
    /// It leads to where one came from.
    Back,
}

pub struct Choice<T> {
    pub text: String,
    pub before: Option<Before>,
    /// It is there, but cannot be chosen now.
    pub is_off: bool,
    /// Another menu comes after it.
    pub opens: bool,
    pub does: T,
}

/// One line of a menu. `T` is what the program does when it is chosen.
pub enum Item<T> {
    Choice(Choice<T>),
    /// Between two groups.
    Line,
}

impl<T> Item<T> {
    pub fn choice(text: impl Into<String>, does: T) -> Self {
        Self::Choice(Choice { text: text.into(), before: None, is_off: false, opens: false, does })
    }

    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Item<U> {
        match self {
            Self::Choice(Choice { text, before, is_off, opens, does }) => {
                Item::Choice(Choice { text, before, is_off, opens, does: change(does) })
            }
            Self::Line => Item::Line,
        }
    }

    fn high(&self) -> f32 {
        match self {
            Self::Choice(_) => ROW,
            Self::Line => GROUP,
        }
    }
}

pub struct Menu<T> {
    popup: Popup,
    items: Vec<Item<T>>,
    /// The texts begin beside the icons and marks, if there are any.
    has_before: bool,
    /// How far the rows have gone up.
    rolled: f32,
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
    /// Has to come right after a click. It is on a layer, or on the window if there is none. `around` is what it must not cover.
    pub fn new<'l>(
        ui: &mut Ui,
        (on, side): (impl Into<Option<&'l Layer>>, Side),
        around: Rect,
        items: Vec<Item<T>>,
    ) -> Self {
        let popup = Popup { on: on.into().cloned(), around, side, size: (0, 0), takes_clicks: true };
        let mut menu = Self { popup, items: Vec::new(), has_before: false, rolled: 0.0, marked: None, pointer: None };
        menu.fill(ui, items);
        menu
    }

    /// For a click on a place that is no button. It opens right there, and never goes out of its room.
    pub fn at<'l>(
        ui: &mut Ui,
        on: impl Into<Option<&'l Layer>>,
        spot: Vec2,
        (room, is_from_right): (Rect, bool),
        items: Vec<Item<T>>,
    ) -> Self {
        let mut menu = Self::new(ui, (on, Side::Below), room, items);
        let size = vec2(menu.popup.size.0 as f32, menu.popup.size.1 as f32) - Vec2::splat(2.0 * MARGIN);
        let left = if is_from_right { spot.x - size.x } else { spot.x };
        let left = left.min(room.max.x - size.x).max(room.min.x);
        let top = spot.y.min(room.max.y - size.y).max(room.min.y);
        // It opens below the middle of this, and its shadow lies over it.
        menu.popup.around = rect(left, top - MARGIN - 1.0, size.x, 1.0);
        menu
    }

    /// Other rows in the same place, such as those of the menu behind one of them.
    pub fn fill(&mut self, ui: &mut Ui, items: Vec<Item<T>>) {
        self.has_before = items.iter().any(|item| matches!(item, Item::Choice(Choice { before: Some(_), .. })));
        let mut wide = LEAST;
        for item in &items {
            if let Item::Choice(Choice { text, opens, .. }) = item {
                let arrow = if *opens { ICON } else { 0.0 };
                wide = wide.max(line(ui, text).size.x + 2.0 * INNER + before(self.has_before) + arrow);
            }
        }
        let high = items.iter().map(Item::high).sum::<f32>().min(HIGHEST);
        let around_all = 2.0 * (PADDING + MARGIN);
        self.popup.size = ((wide + around_all).ceil() as u32, (high + around_all).ceil() as u32);
        // It can be the same menu, in which only a word has changed.
        if items.len() != self.items.len() {
            (self.marked, self.rolled) = (None, 0.0);
        }
        self.items = items;
    }

    pub fn popup(&self) -> Popup {
        self.popup.clone()
    }

    pub fn draw(&mut self, ui: &mut Ui, is_from_right: bool) -> (Look, Answer<T>) {
        let mut answer = self.follow_keys(ui, is_from_right);
        let ground = ui.area().shrink(MARGIN);
        panel(ui, ground, CORNERS);
        let inner = ground.shrink(PADDING);
        let most = (self.items.iter().map(Item::high).sum::<f32>() - inner.height()).max(0.0);
        self.rolled = (self.rolled - ui.ctx.input.scroll.y).clamp(0.0, most.ceil());
        let has_before = self.has_before;
        ui.clipped(inner, |ui| {
            let mut top = inner.min.y - self.rolled;
            for (number, item) in self.items.iter().enumerate() {
                let row = rect(inner.min.x, top, inner.width(), item.high());
                top += item.high();
                if row.max.y <= inner.min.y || row.min.y >= inner.max.y {
                    continue;
                }
                let Item::Choice(choice) = item else {
                    let (middle, color) = (row.center().y.round(), ui.surface.separator());
                    ui.painter().line(vec2(row.min.x + INNER, middle), vec2(row.max.x - INNER, middle), 1.0, color);
                    continue;
                };
                let is_marked = self.marked == Some(number);
                if !choice.is_off {
                    let response = button(ui, ("choice", number), row, is_marked);
                    tell(ui, &response, row, choice, is_marked);
                    if response.clicked {
                        answer = Answer::Chosen(choice.does.clone());
                    }
                }
                show_choice(ui, row, choice, has_before, is_from_right);
            }
        });
        if most > 0.0 {
            let part = inner.height() / (inner.height() + most);
            let (long, left) =
                (inner.height() * part, if is_from_right { ground.min.x + 2.0 } else { ground.max.x - 5.0 });
            let (bar, color) = (rect(left, inner.min.y + self.rolled * part, 3.0, long), ui.surface.separator());
            ui.painter().fill(bar, Corners::Capsule, color);
        }
        let ground = crate::parts::area(ground).rounded(CORNERS as i32);
        (Look { input: None, blurred: ground }, answer)
    }

    fn follow_keys(&mut self, ui: &mut Ui, is_from_right: bool) -> Answer<T> {
        let input = &mut ui.ctx.input;
        if input.pointer != self.pointer {
            (self.pointer, self.marked) = (input.pointer, None);
        }
        // A slow picture can hold several of them.
        let mut count = |key| std::iter::from_fn(|| input.take_key(key).then_some(())).count();
        let (down, up) = (count(Key::Down), count(Key::Up));
        let (home, end) = (input.take_key(Key::Home), input.take_key(Key::End));
        let does = [Key::Enter, Key::Space].map(|key| input.take_key(key)).contains(&true);
        let (left, right) = (input.take_key(Key::Left), input.take_key(Key::Right));
        let (goes_back, goes_in) = if is_from_right { (right, left) } else { (left, right) };
        if input.take_key(Key::Escape) {
            return Answer::Closed;
        }
        let choice = |item: &Item<T>| matches!(item, Item::Choice(Choice { is_off: false, .. }));
        let choices = self.items.iter().enumerate().filter(|(_, item)| choice(item));
        let choices: Vec<usize> = choices.map(|(number, _)| number).collect();
        if home || end {
            self.marked = go(&choices, None, home);
        }
        for is_down in std::iter::repeat_n(true, down).chain(std::iter::repeat_n(false, up)) {
            self.marked = go(&choices, self.marked, is_down);
        }
        if down + up > 0 || home || end {
            self.keep_in_sight();
        }
        let back = |item: &Item<T>| match item {
            Item::Choice(Choice { before: Some(Before::Back), does, .. }) => Some(does.clone()),
            _ => None,
        };
        if let Some(back) = self.items.iter().find_map(back).filter(|_| goes_back) {
            return Answer::Chosen(back);
        }
        match self.marked.and_then(|number| self.items.get(number)) {
            Some(Item::Choice(Choice { does: what, opens, is_off: false, .. })) if does || goes_in && *opens => {
                Answer::Chosen(what.clone())
            }
            _ => Answer::Open,
        }
    }

    fn keep_in_sight(&mut self) {
        let Some(marked) = self.marked else { return };
        let top: f32 = self.items.iter().take(marked).map(Item::high).sum();
        // Drawing keeps it within the rows.
        self.rolled = self.rolled.clamp((top + ROW - HIGHEST).max(0.0), top.max(top + ROW - HIGHEST));
    }
}

fn tell<T>(ui: &mut Ui, response: &Response, row: Rect, choice: &Choice<T>, is_marked: bool) {
    ui.describe(|| {
        let node = AccessNode::new(response.id, Role::ListItem, row, &choice.text).selected(is_marked);
        match choice.before {
            Some(Before::Check(is_on) | Before::Radio(is_on)) => node.toggled(is_on),
            _ => node,
        }
    });
}

fn show_choice<T>(ui: &mut Ui, row: Rect, choice: &Choice<T>, has_before: bool, is_from_right: bool) {
    let place =
        |left: f32, wide: f32| if is_from_right { row.max.x - INNER - left - wide } else { row.min.x + INNER + left };
    let color = if choice.is_off { ui.surface.secondary().fade(0.6) } else { ui.surface.text() };
    let square = rect(place(0.0, ICON), row.center().y - ICON / 2.0, ICON, ICON);
    match &choice.before {
        Some(Before::Icon(icon)) => show_icon(ui, square, icon),
        Some(Before::Sign(sign)) => ui.painter().icon(square.center(), 18.0, *sign, color),
        Some(Before::Check(is_on)) => show_check(ui, square, *is_on, color),
        Some(Before::Radio(is_on)) => {
            let ring = Rect::from_center_size(square.center(), vec2(14.0, 14.0));
            ui.painter().stroke(ring, Corners::Capsule, 1.4, color);
            if *is_on {
                ui.painter().fill(ring.shrink(3.5), Corners::Capsule, color);
            }
        }
        Some(Before::Back) => arrow(ui, square.center(), vec2(if is_from_right { 1.0 } else { -1.0 }, 0.0), color),
        None => {}
    }
    if choice.opens {
        let end = if is_from_right { row.min.x + INNER } else { row.max.x - INNER };
        arrow(ui, vec2(end, row.center().y), vec2(if is_from_right { -1.0 } else { 1.0 }, 0.0), color);
    }
    let text = line(ui, &choice.text);
    let left = place(before(has_before), text.size.x);
    ui.painter().text(vec2(left.round(), (row.center().y - text.size.y / 2.0).round()), &text, color);
}

fn show_check(ui: &mut Ui, square: Rect, is_on: bool, color: Color) {
    let own = Rect::from_center_size(square.center(), vec2(14.0, 14.0));
    ui.painter().stroke(own, 4.0, 1.4, color);
    if is_on {
        let middle = own.center();
        let [first, low, last] = [vec2(-3.5, 0.0), vec2(-1.0, 2.5), vec2(3.5, -2.5)].map(|at| middle + at);
        ui.painter().line(first, low, 1.6, color);
        ui.painter().line(low, last, 1.6, color);
    }
}

/// Points this way, which has the length one.
pub fn arrow(ui: &mut Ui, middle: Vec2, way: Vec2, color: Color) {
    const HALF: f32 = 4.0;
    let (tip, across) = (middle + way * (HALF / 2.0), vec2(way.y, way.x) * HALF);
    let back = middle - way * (HALF / 2.0);
    ui.painter().line(back + across, tip, 1.5, color);
    ui.painter().line(back - across, tip, 1.5, color);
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
fn before(has_before: bool) -> f32 {
    if has_before { ICON + INNER } else { 0.0 }
}

fn line(ui: &mut Ui, text: &str) -> std::sync::Arc<TextLayout> {
    layout_line(ui, text, &TEXT, LONGEST)
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::input::{Event, Key};
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, rect, vec2};
    use plumora_surface::Side;

    use super::{Answer, Item, Menu, go};
    use crate::surface::{Depth, Edges, Keys, Layer, ScreenId};

    /// What a picture makes of these keys, after the one in which the menu opened.
    fn pressed(keys: &[Key]) -> Answer<u32> {
        let on = Layer {
            name: "on",
            screen: ScreenId::default(),
            depth: Depth::Top,
            edges: Edges::default(),
            size: (0, 0),
            keeps: 0,
            keys: Keys::Never,
        };
        let mut ctx = Context::new(TextEngine::new());
        let (mut menu, mut answer) = (None, Answer::Open);
        // Enter waits for a picture of its own.
        for keys in [&[], keys, &[]] {
            let events: Vec<Event> = keys.iter().map(|key| Event::Key(*key)).collect();
            ctx.run(Viewport::new(vec2(400.0, 400.0), 1.0), 0.0, events, |ctx| {
                Ui::root(ctx, |ui| {
                    let items = || (0..6).map(|number| Item::choice(format!("{number}"), number)).collect();
                    let menu = menu
                        .get_or_insert_with(|| Menu::new(ui, (&on, Side::Above), rect(0.0, 0.0, 10.0, 10.0), items()));
                    // It may be laid out twice, and the keys are gone then.
                    let now = menu.draw(ui, false).1;
                    if !matches!(now, Answer::Open) {
                        answer = now;
                    }
                });
            });
        }
        answer
    }

    #[test]
    fn no_key_is_lost_in_a_slow_picture() {
        let chosen = |keys: &[Key]| match pressed(keys) {
            Answer::Chosen(number) => Some(number),
            _ => None,
        };
        assert_eq!(chosen(&[Key::Down, Key::Down, Key::Down, Key::Enter]), Some(2));
        assert_eq!(chosen(&[Key::Up, Key::Up, Key::Enter]), Some(4));
        assert_eq!(chosen(&[Key::Down]), None);
    }

    #[test]
    fn keys_go_around_and_leave_lines_out() {
        let choices = [0, 2, 3];
        assert_eq!((go(&choices, None, true), go(&choices, None, false)), (Some(0), Some(3)));
        assert_eq!((go(&choices, Some(0), true), go(&choices, Some(2), false)), (Some(2), Some(0)));
        assert_eq!((go(&choices, Some(3), true), go(&choices, Some(0), false)), (Some(0), Some(3)));
        assert_eq!((go(&[], None, true), go(&[], None, false)), (None, None));
    }
}
