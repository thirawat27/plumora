//! What lies around the card: a row with everybody who could log in, and in the corners the desktop and the way out.

use alovira::text::TextAlign;
use alovira::{Color, Rect, TextStyle, Ui, Vec2, icons, rect, vec2};
use plumora_look::door::face;
use plumora_look::surface::{Layer, Side};
use plumora_look::{Before, Choice, Desktop, Item, Menu, button, layout, layout_line, panel, told};

use crate::shown::{Does, Shown, Who};

/// What the corners take from the screen.
pub const HIGH: f32 = AWAY + ROW + 12.0;

/// Between the corners of the screen and what lies there.
const AWAY: f32 = 16.0;
const CORNERS: f32 = 16.0;
const PAD: f32 = 4.0;
const ROW: f32 = 48.0;
const INNER: f32 = ROW - 2.0 * PAD;

/// Of a button that is not there.
pub const NOWHERE: Rect = Rect { min: Vec2::new(-1.0, -1.0), max: Vec2::new(-1.0, -1.0) };

/// One of the row, and its picture.
const CELL: Vec2 = Vec2::new(104.0, 82.0);
const FACE: f32 = 44.0;
/// What the row takes from the screen, with the room above it.
const OTHERS: f32 = CELL.y + 2.0 * PAD + 14.0;

const NAME: TextStyle = TextStyle::new(12.5).align(TextAlign::Center).max_lines(1);
const TEXT: TextStyle = TextStyle::new(14.0).max_lines(1);

/// A panel in a corner of the screen, with room for something so wide. `at_end` is where lines end.
fn corner(ui: &mut Ui, wide: f32, at_end: bool, is_from_right: bool) -> Rect {
    let (all, wide) = (ui.area(), wide + 2.0 * PAD);
    let left = if at_end == is_from_right { all.min.x + AWAY } else { all.max.x - AWAY - wide };
    let place = rect(left.round(), all.max.y - AWAY - ROW, wide, ROW);
    panel(ui, place, CORNERS);
    place.shrink(PAD)
}

/// Where the button for the keyboard on the screen is: beside the way out.
pub fn keys_place(ui: &mut Ui, desktop: &Desktop, shown: &Shown) -> Rect {
    let is_from_right = desktop.words.is_from_right();
    let beside = if shown.ways.is_empty() { 0.0 } else { ROW + 8.0 };
    let all = ui.area();
    let left = if is_from_right { all.min.x + AWAY + beside } else { all.max.x - AWAY - beside - ROW };
    let place = rect(left.round(), all.max.y - AWAY - ROW, ROW, ROW);
    panel(ui, place, CORNERS);
    place.shrink(PAD)
}

/// Which desktop begins, and the way out. Also says where both buttons are.
pub fn corners(ui: &mut Ui, desktop: &Desktop, layer: &Layer, shown: &mut Shown) -> (Option<Does>, [Rect; 2]) {
    let is_from_right = desktop.words.is_from_right();
    let mut places = [NOWHERE; 2];
    let mut opens = None;
    let is_open = |at: Rect| {
        shown.menu.as_ref().is_some_and(|(screen, menu)| *screen == layer.screen && menu.popup().around == at)
    };
    // Of one alone nobody has to know.
    if let Some(session) = shown.sessions.get(shown.session).filter(|_| shown.sessions.len() > 1) {
        let name = layout_line(ui, &session.name, &TEXT, 200.0);
        let place = corner(ui, name.size.x + 62.0, false, is_from_right);
        places[0] = place;
        let response = button(ui, "desktop", place, is_open(place));
        told(ui, &response, place, &session.name);
        if response.clicked {
            let row = |(number, session): (usize, &plumora_look::programs::Session)| {
                Item::Choice(Choice {
                    text: session.name.clone(),
                    before: Some(Before::Radio(number == shown.session)),
                    is_off: false,
                    opens: false,
                    does: Does::Session(number),
                })
            };
            opens = Some((place, shown.sessions.iter().enumerate().map(row).collect()));
        }
        let from_start = |far: f32| if is_from_right { place.max.x - far } else { place.min.x + far };
        let (ink, quiet, middle) = (ui.surface.text(), ui.surface.secondary(), place.center().y);
        ui.painter().icon(vec2(from_start(18.0), middle), 18.0, icons::LAPTOP, quiet);
        let left = if is_from_right { from_start(34.0) - name.size.x } else { from_start(34.0) };
        ui.painter().text(vec2(left.round(), (middle - 0.5 * name.size.y).round()), &name, ink);
        ui.painter().icon(vec2(from_start(place.width() - 14.0), middle), 14.0, icons::CHEVRON_UP, quiet);
    }
    if !shown.ways.is_empty() {
        let place = corner(ui, INNER, true, is_from_right);
        places[1] = place;
        let response = button(ui, "leave", place, is_open(place));
        told(ui, &response, place, desktop.words.say("Log out or shut down"));
        if response.clicked {
            let row = |way: &crate::power::Way| Item::choice(desktop.words.say(way.words()), Does::Way(*way));
            opens = Some((place, shown.ways.iter().map(row).collect()));
        }
        let ink = ui.surface.text();
        ui.painter().icon(place.center(), 20.0, icons::POWER, ink);
    }
    let Some((place, items)) = opens else { return (None, places) };
    shown.menu = Some((layer.screen, Menu::new(ui, (layer, Side::Above), place, items)));
    (Some(Does::Changes), places)
}

/// Where a menu lies that belongs to this button. Its own shadow is a part of it.
pub fn above(all: Rect, button: Rect, (wide, high): (u32, u32)) -> Rect {
    const SHADOW: f32 = 8.0;
    let (wide, high) = (wide as f32, high as f32);
    // Along the edge of the screen that is nearer.
    let is_right = button.center().x > all.center().x;
    let left = if is_right { button.max.x + PAD + SHADOW - wide } else { button.min.x - PAD - SHADOW };
    rect(left.round(), (button.min.y - PAD - high).max(all.min.y).round(), wide, high)
}

pub fn high_of_others(shown: &Shown) -> f32 {
    match shown.people.len() {
        0 => 0.0,
        1 => ROW + 14.0,
        _ => OTHERS,
    }
}

/// Everybody of this computer, and at the end somebody whose name has to be typed.
pub fn others(ui: &mut Ui, desktop: &Desktop, room: Rect, shown: &mut Shown) -> Option<Does> {
    if shown.people.len() < 2 {
        return one(ui, desktop, room, shown);
    }
    let count = shown.people.len() + 1;
    let fits = (((room.width() - 2.0 * (AWAY + PAD)) / CELL.x) as usize).clamp(1, count);
    // With more of them there is an arrow at both ends, as wide as half of one.
    let (fits, arrow) = if fits < count { (fits.saturating_sub(1).max(1), 0.5 * CELL.x) } else { (fits, 0.0) };
    shown.first = shown.first.min(count - fits);
    let wide = fits as f32 * CELL.x + 2.0 * (arrow + PAD);
    let ground = rect((room.center().x - 0.5 * wide).round(), room.min.y, wide, CELL.y + 2.0 * PAD);
    panel(ui, ground, CORNERS);
    let inner = ground.shrink(PAD);
    let is_from_right = desktop.words.is_from_right();
    let place = |far: f32, wide: f32| {
        let left = if is_from_right { inner.max.x - far - wide } else { inner.min.x + far };
        rect(left, inner.min.y, wide, CELL.y)
    };
    let mut does = None;
    let ink = ui.surface.text();
    for cell in 0..fits {
        let number = shown.first + cell;
        let place = place(arrow + cell as f32 * CELL.x, CELL.x);
        let person = shown.people.get(number);
        let is_on = match shown.who {
            Who::Person(who) => who == number,
            Who::Other(_) => person.is_none(),
        };
        let name = person.map_or(desktop.words.say("Somebody else"), |person| &person.name);
        let response = button(ui, ("person", number), place, is_on);
        told(ui, &response, place, name);
        if response.clicked {
            does = Some(if person.is_some() { Does::Person(number) } else { Does::Other });
        }
        let round = rect(place.center().x - 0.5 * FACE, place.min.y + 8.0, FACE, FACE);
        match person {
            Some(person) => face(ui, round, person.picture.as_deref()),
            None => {
                let fill = ui.surface.fill();
                ui.painter().fill(round, 0.5 * FACE, fill);
                ui.painter().icon(round.center(), 20.0, icons::PLUS, ink);
            }
        }
        let name = layout(ui, name, &NAME, Some(CELL.x - 8.0));
        ui.painter().text(vec2(place.min.x + 4.0, (round.max.y + 6.0).round()), &name, ink);
    }
    if arrow > 0.0 {
        let quiet = ui.surface.secondary();
        let most = count - fits;
        for (name, far, icon, is_there) in [
            ("before", 0.0, [icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT], shown.first > 0),
            ("after", inner.width() - arrow, [icons::CHEVRON_RIGHT, icons::CHEVRON_LEFT], shown.first < most),
        ] {
            let place = place(far, arrow);
            if is_there && button(ui, name, place, false).clicked {
                // The last one stays in sight.
                let step = (fits - 1).max(1);
                shown.first =
                    if name == "before" { shown.first.saturating_sub(step) } else { (shown.first + step).min(most) };
                does = Some(Does::Changes);
            }
            let ink = if is_there { quiet } else { quiet.fade(0.3) };
            ui.painter().icon(place.center(), 18.0, icon[usize::from(is_from_right)], ink);
        }
    }
    does
}

/// With one person alone there is only one other thing to choose.
fn one(ui: &mut Ui, desktop: &Desktop, room: Rect, shown: &Shown) -> Option<Does> {
    let person = shown.people.first()?;
    let (name, does) = match shown.who {
        Who::Person(_) => (desktop.words.say("Somebody else"), Does::Other),
        Who::Other(_) => (person.name.as_str(), Does::Person(0)),
    };
    let text = layout_line(ui, name, &TEXT, 240.0);
    let wide = text.size.x + 28.0 + 2.0 * PAD;
    let ground = rect((room.center().x - 0.5 * wide).round(), room.min.y, wide, ROW);
    panel(ui, ground, CORNERS);
    let place = ground.shrink(PAD);
    let response = button(ui, "other", place, false);
    told(ui, &response, place, name);
    let ink: Color = ui.surface.text();
    let at = place.center() - text.size * 0.5;
    ui.painter().text(vec2(at.x.round(), at.y.round()), &text, ink);
    response.clicked.then_some(does)
}
