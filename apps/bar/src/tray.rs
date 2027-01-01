//! The icons of programs that go on without a window, and the menus of these programs.

use alovira::{Rect, Response, TextStyle, Ui, rect, vec2};
use plumora_look::link::{Act, Line, Mark, Sign, SignAct, SignMenu};
use plumora_look::settings::Edge;
use plumora_look::surface::{Layer, Side};
use plumora_look::{Before, CALLS, Choice, Desktop, Item, arrow, button, layout, show_sign};

use crate::rail::Rail;
use crate::teller::{Teller, side};

const SIGN: f32 = 34.0;
const ICON: f32 = 20.0;
const CORNER: f32 = 11.0;
/// Of the button for those that have no room.
const ARROW: f32 = 28.0;
const LABEL: TextStyle = TextStyle::new(13.0).max_lines(1);
const LONGEST: f32 = 90.0;
/// On a bar that is shorter than this there are fewer icons.
const SHORT: f32 = 1200.0;

/// What somebody chooses in a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    /// A sign for which there was no room.
    Use(u32),
    Choose(i32),
    /// The menu behind a line.
    Open(i32),
    Back,
}

#[derive(Default)]
pub struct Tray {
    signs: Vec<Sign>,
    /// Whose menu somebody wants, and where it opens.
    asked: Option<(u32, Spot)>,
    told: Option<SignMenu>,
    /// The lines behind which one has gone.
    path: Vec<i32>,
    is_open: bool,
    /// The menu is not what it was when it was shown last.
    is_new: bool,
    /// Its program has not heard yet that this menu is closed.
    left: Option<u32>,
}

/// Where a menu opens on a bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub on: Layer,
    pub side: Side,
    pub around: Rect,
}

impl Tray {
    pub fn hear_signs(&mut self, signs: Vec<Sign>) {
        self.signs = signs;
    }

    /// Whether the menu that is open has gone.
    pub fn hear_menu(&mut self, menu: Option<SignMenu>) -> bool {
        let Some(menu) = menu else {
            let was_open = std::mem::take(&mut self.is_open);
            self.told = None;
            return was_open;
        };
        if self.asked.as_ref().is_some_and(|(sign, _)| *sign == menu.sign) {
            (self.told, self.is_new) = (Some(menu), true);
        }
        false
    }

    /// A menu that has come and is to be shown on this layer.
    pub fn open(&mut self, on: &Layer, desktop: &Desktop) -> Option<(Spot, Vec<Item<Does>>)> {
        let (_, spot) = self.asked.as_ref().filter(|(_, spot)| spot.on == *on && !self.is_open)?;
        let spot = spot.clone();
        self.told.as_ref()?;
        self.path.clear();
        (self.is_open, self.is_new) = (true, false);
        Some((spot, self.items(desktop)))
    }

    /// The open menu again, if it has changed.
    pub fn changed(&mut self, desktop: &Desktop) -> Option<Vec<Item<Does>>> {
        (self.is_open && std::mem::take(&mut self.is_new)).then(|| self.items(desktop))
    }

    /// Somebody has closed it.
    pub fn close(&mut self) {
        if std::mem::take(&mut self.is_open) {
            self.left = self.asked.take().map(|(sign, _)| sign);
            self.told = None;
        }
    }

    /// Has to come before anything else is done with a sign.
    pub fn tell(&mut self, desktop: &mut Desktop) {
        if let Some(number) = self.left.take() {
            desktop.act(Act::Sign { number, does: SignAct::Leave });
        }
    }

    fn ask(&mut self, number: u32, spot: Spot, does: SignAct, desktop: &mut Desktop) {
        (self.asked, self.told) = (Some((number, spot)), None);
        desktop.act(Act::Sign { number, does });
    }

    /// Says whether the menu stays.
    pub fn act(&mut self, does: Does, spot: Spot, desktop: &mut Desktop) -> bool {
        let number = self.asked.as_ref().map(|(sign, _)| *sign);
        match (does, number) {
            (Does::Use(number), _) => self.ask(number, spot, SignAct::Use, desktop),
            (Does::Choose(line), Some(number)) => {
                desktop.act(Act::Sign { number, does: SignAct::Choose(line) });
                (self.is_open, self.asked, self.told) = (false, None, None);
            }
            (Does::Open(line), Some(number)) => {
                desktop.act(Act::Sign { number, does: SignAct::Open(line) });
                self.path.push(line);
                self.is_new = true;
                return true;
            }
            (Does::Back, Some(_)) => {
                self.path.pop();
                self.is_new = true;
                return true;
            }
            (_, None) => {}
        }
        false
    }

    fn items(&mut self, desktop: &Desktop) -> Vec<Item<Does>> {
        let Some(menu) = &self.told else { return Vec::new() };
        let (lines, name) = follow(&menu.lines, &mut self.path);
        let mut items = Vec::new();
        if let Some(name) = name {
            let mut back = Choice { text: name.into(), before: None, is_off: false, opens: false, does: Does::Back };
            back.before = Some(Before::Back);
            items.extend([Item::Choice(back), Item::Line]);
        }
        items.extend(lines.iter().map(|line| item(line, desktop)));
        items
    }

    /// Which of them a bar of this length shows, and whether there are more.
    fn shown(&self, rail: &Rail) -> (Vec<&Sign>, bool) {
        let most = if rail.long() < SHORT { 3 } else { 5 };
        if self.signs.len() <= most {
            return (self.signs.iter().collect(), false);
        }
        let calls = self.signs.iter().filter(|sign| sign.calls).take(most).count();
        let (mut calling, mut others) = (calls, most - calls);
        let is_shown = |sign: &&Sign| {
            let left = if sign.calls { &mut calling } else { &mut others };
            let has_room = *left > 0;
            *left = left.saturating_sub(1);
            has_room
        };
        (self.signs.iter().filter(is_shown).collect(), true)
    }

    pub fn long(&self, ui: &mut Ui, rail: &Rail) -> f32 {
        let (shown, has_more) = self.shown(rail);
        let signs: f32 = shown.iter().map(|sign| SIGN + label(ui, sign, rail)).sum();
        signs + if has_more { ARROW } else { 0.0 }
    }

    /// Says where somebody wants to see those that have no room.
    pub fn show(&mut self, ui: &mut Ui, teller: &mut Teller, start: f32, desktop: &mut Desktop) -> Option<Rect> {
        let rail = teller.rail;
        let (shown, has_more) = self.shown(&rail);
        let shown: Vec<Sign> = shown.into_iter().cloned().collect();
        let (mut at, mut wanted) = (start, None);
        if has_more {
            let place = rail.place(at, ARROW);
            let response = button(ui, "more signs", place, false);
            let way = match teller.edge {
                Edge::Bottom => vec2(0.0, -1.0),
                Edge::Top => vec2(0.0, 1.0),
                Edge::Left => vec2(1.0, 0.0),
                Edge::Right => vec2(-1.0, 0.0),
            };
            let color = ui.surface.text();
            arrow(ui, place.center(), way, color);
            teller.tell(ui, &response, place, desktop.words.say("More icons"));
            wanted = response.clicked.then_some(place);
            at += ARROW;
        }
        for (slot, sign) in shown.iter().enumerate() {
            let long = SIGN + label(ui, sign, &rail);
            let place = rail.place(at, long);
            at += long;
            let response = show_one(ui, slot, place, &rail, sign, desktop);
            teller.tell(ui, &response, place, if sign.tip.is_empty() { &sign.name } else { &sign.tip });
            let Some(does) = meant(&response, desktop.middle, scrolled(ui)) else { continue };
            if !matches!(does, SignAct::Use | SignAct::Menu) {
                desktop.act(Act::Sign { number: sign.number, does });
                continue;
            }
            let spot = Spot { on: teller.on.clone(), side: side(teller.edge), around: rail.across(place) };
            self.ask(sign.number, spot, does, desktop);
        }
        wanted
    }

    /// The menu with those that have no room.
    pub fn others(&self, rail: &Rail, pixels: u32, desktop: &Desktop) -> Vec<Item<Does>> {
        let (shown, _) = self.shown(rail);
        let others = self.signs.iter().filter(|sign| !shown.iter().any(|other| other.number == sign.number));
        let item = |sign: &Sign| {
            let before = Some(Before::Icon(desktop.programs.icon_of_sign(sign, pixels)));
            let (text, does) = (sign.name.clone(), Does::Use(sign.number));
            Item::Choice(Choice { text, before, is_off: false, opens: false, does })
        };
        others.map(item).collect()
    }
}

fn show_one(ui: &mut Ui, slot: usize, place: Rect, rail: &Rail, sign: &Sign, desktop: &Desktop) -> Response {
    if sign.calls {
        ui.painter().fill(place, 12.0, CALLS.fade(0.24));
    }
    let response = button(ui, ("sign", sign.number), place, false);
    let first = if rail.is_mirrored { place.max.x - SIGN } else { place.min.x };
    let middle = if rail.is_upright { place.center() } else { vec2(first + SIGN / 2.0, place.center().y) };
    let icon = Rect::from_center_size(middle, vec2(ICON, ICON));
    let scale = ui.ctx.pixels_per_point();
    let pixels = |long: f32| (long * scale).round() as u32;
    show_sign(ui, icon, slot, &desktop.programs.icon_of_sign(sign, pixels(ICON)));
    if let Some(corner) = sign.corner.as_ref().and_then(|it| desktop.programs.icon_drawn(it, pixels(CORNER))) {
        let place = rect(icon.max.x - CORNER + 2.0, icon.max.y - CORNER + 2.0, CORNER, CORNER);
        show_sign(ui, place, ("corner", slot), &corner);
    }
    if !sign.label.is_empty() && !rail.is_upright {
        let (text, color) = (layout(ui, &sign.label, &LABEL, Some(LONGEST)), ui.surface.text());
        let left = if rail.is_mirrored { first - text.size.x } else { first + SIGN };
        ui.painter().text(vec2(left.round(), (middle.y - text.size.y / 2.0).round()), &text, color);
    }
    response
}

/// How much longer a sign is for the words beside it.
fn label(ui: &mut Ui, sign: &Sign, rail: &Rail) -> f32 {
    let has_none = sign.label.is_empty() || rail.is_upright;
    if has_none { 0.0 } else { layout(ui, &sign.label, &LABEL, Some(LONGEST)).size.x + 8.0 }
}

/// What somebody does with a sign. `is_middle` is whether the middle button was pressed, wherever that was.
fn meant(response: &Response, is_middle: bool, scrolled: Option<SignAct>) -> Option<SignAct> {
    match response {
        Response { clicked: true, .. } => Some(SignAct::Use),
        Response { secondary_clicked: true, .. } => Some(SignAct::Menu),
        Response { hovered: true, .. } if is_middle => Some(SignAct::Second),
        Response { hovered: true, .. } => scrolled,
        _ => None,
    }
}

/// As the programs count it. A step of a wheel is 15 points.
fn scrolled(ui: &Ui) -> Option<SignAct> {
    let far = ui.ctx.input.scroll * (120.0 / 15.0);
    let (up, across) = (far.y.round() as i32, far.x.round() as i32);
    ((up, across) != (0, 0)).then_some(SignAct::Scroll(up, across))
}

/// The lines behind those of the path, and the text of the last one. What is not there any more is left out of the path.
fn follow<'a>(lines: &'a [Line], path: &mut Vec<i32>) -> (&'a [Line], Option<&'a str>) {
    let mut now: (&[Line], Option<&str>) = (lines, None);
    for (deep, number) in path.iter().enumerate() {
        match now.0.iter().find(|line| line.number == *number) {
            Some(line) => now = (&line.lines, Some(&line.text)),
            None => {
                path.truncate(deep);
                break;
            }
        }
    }
    now
}

fn item(line: &Line, desktop: &Desktop) -> Item<Does> {
    if line.text.is_empty() {
        return Item::Line;
    }
    // In a menu the icons are as large as on the bar.
    let icon = |drawn| desktop.programs.icon_drawn(drawn, ICON as u32).map(Before::Icon);
    let before = match line.mark {
        Some(Mark::Check(is_on)) => Some(Before::Check(is_on)),
        Some(Mark::Radio(is_on)) => Some(Before::Radio(is_on)),
        None => line.icon.as_ref().and_then(icon),
    };
    let opens = line.opens || !line.lines.is_empty();
    let does = if opens { Does::Open(line.number) } else { Does::Choose(line.number) };
    Item::Choice(Choice { text: line.text.clone(), before, is_off: line.is_off, opens, does })
}

#[cfg(test)]
mod tests {
    use alovira::context::Viewport;
    use alovira::input::Event;
    use alovira::text::TextEngine;
    use alovira::{Context, Ui, rect, vec2};
    use plumora_look::button;
    use plumora_look::link::{Line, Sign, SignAct};
    use plumora_look::settings::Edge;

    use super::{Tray, follow, meant};
    use crate::rail::Rail;

    fn line(number: i32, lines: Vec<Line>) -> Line {
        Line { number, text: format!("line {number}"), lines, ..Line::default() }
    }

    #[test]
    fn the_middle_button_counts_only_on_the_sign() {
        let mut ctx = Context::new(TextEngine::new());
        let mut time = 0.0;
        let mut press = |at, scrolled: Option<SignAct>| {
            let mut does = None;
            for _ in 0..2 {
                time += 0.016;
                let events = vec![Event::PointerMoved(at)];
                ctx.run(Viewport::new(vec2(200.0, 60.0), 1.0), time, events, |ctx| {
                    Ui::root(ctx, |ui| {
                        let response = button(ui, "sign", rect(10.0, 10.0, 34.0, 34.0), false);
                        does = meant(&response, true, scrolled.clone());
                    });
                });
            }
            does
        };
        assert_eq!(press(vec2(20.0, 20.0), None), Some(SignAct::Second));
        assert_eq!(press(vec2(120.0, 20.0), Some(SignAct::Scroll(120, 0))), None);
    }

    #[test]
    fn a_path_ends_where_its_line_has_gone() {
        let lines = [line(1, vec![line(2, vec![line(3, Vec::new())])]), line(4, Vec::new())];
        let mut path = vec![1, 2];
        let (behind, name) = follow(&lines, &mut path);
        assert_eq!((behind[0].number, name), (3, Some("line 2")));
        let mut path = vec![1, 9, 2];
        assert_eq!(follow(&lines, &mut path).1, Some("line 1"));
        assert_eq!(path, [1]);
    }

    #[test]
    fn a_sign_that_calls_has_room_before_the_others() {
        let sign = |number: u32| Sign { number, calls: number == 7, ..Sign::default() };
        let mut tray = Tray::default();
        let rail = Rail::new(rect(0.0, 0.0, 1000.0, 56.0), Edge::Bottom, false);
        let numbers = |tray: &Tray| {
            let (shown, has_more) = tray.shown(&rail);
            (shown.iter().map(|sign| sign.number).collect::<Vec<_>>(), has_more)
        };
        tray.hear_signs((1..=3).map(sign).collect());
        assert_eq!(numbers(&tray), (vec![1, 2, 3], false));
        tray.hear_signs((1..=9).map(sign).collect());
        assert_eq!(numbers(&tray), (vec![1, 2, 7], true));
    }
}
