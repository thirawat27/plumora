//! The keys and the bars of another desktop, for hands that know it.

use alovira::access::{AccessNode, Role};
use alovira::{ComboBox, Motion, TextStyle, Ui, Weight, Widgets, rect, vec2};
use plumora_base::complain;
use plumora_look::settings::DARK;
use plumora_look::words::to_say;
use plumora_look::{button, layout};

use crate::hands::{self, HANDS, Set};
use crate::here::Here;
use crate::keys::shown;
use crate::rows::{BETWEEN, amount, card, fact, ground, row};
use crate::small;

pub const HAND: &str = to_say("Hands that know another desktop");

/// Shows what a hand changes, and does so only after another click.
pub fn draw(ui: &mut Ui, here: &mut Here) {
    let heading = here.say(HAND);
    here.heading(ui, &heading);
    let now = Set::now(&here.desktop.settings);
    let is = HANDS.iter().position(|hand| Set::of(hand, &now).is_like(&now));
    let id = ui.name("hand");
    // The one that somebody looks at.
    let mut looks: Option<usize> = ui.ctx.get::<Option<usize>>(id).filter(|looks| Some(*looks) != is);
    card(ui, here, |ui, here| {
        let name = here.say("Keys and bars as in");
        let note = looks.or(is).map(|place| here.say(HANDS[place].note)).unwrap_or_default();
        row(ui, here, &name, &note, |ui, here| {
            // Those of somebody who has chosen their own are none of them.
            let mut names: Vec<String> = HANDS.iter().map(|hand| hand.title(&here.desktop.words)).collect();
            names.push(here.say("My own"));
            let mut place = looks.or(is).unwrap_or(HANDS.len());
            names.truncate(HANDS.len() + usize::from(place == HANDS.len()));
            if ComboBox::new(&name, &mut place, &names).width(200.0).show(ui).changed && place < HANDS.len() {
                looks = (Some(place) != is).then_some(place);
            }
        });
        if looks.is_none()
            && let Some(before) = hands::before()
        {
            let name = here.say("Not what you wanted?");
            row(ui, here, &name, "", |ui, here| {
                if ui.button(&*here.say("Back to what it was before")).clicked {
                    for (name, is) in before {
                        here.set_written(name, is);
                    }
                    hands::forget();
                }
            });
        }
    });
    if let Some(place) = looks {
        let then = Set::of(&HANDS[place], &now);
        if preview(ui, here, &now, &then) {
            keep(&now);
            take(here, &then);
            looks = None;
        }
    }
    ui.ctx.set(id, looks);
}

/// All of them as pictures, for somebody who is here for the first time. One click is enough there.
pub fn choices(ui: &mut Ui, here: &mut Here) {
    const GAP: f32 = 12.0;
    const AROUND: f32 = 5.0;
    const NAME: f32 = 38.0;
    const IN_A_ROW: usize = 3;
    let now = Set::now(&here.desktop.settings);
    let is = HANDS.iter().position(|hand| Set::of(hand, &now).is_like(&now));
    let is_dark = here.desktop.settings.get(&DARK);
    let wide = (ui.available_width() - (IN_A_ROW - 1) as f32 * GAP) / IN_A_ROW as f32;
    let high = 0.5625 * (wide - 2.0 * AROUND);
    let one = high + AROUND + NAME;
    let whole = ui.allocate(vec2(ui.available_width(), HANDS.len().div_ceil(IN_A_ROW) as f32 * (one + GAP) - GAP));
    for (number, hand) in HANDS.iter().enumerate() {
        let (column, line) = (number % IN_A_ROW, number / IN_A_ROW);
        let column = if here.is_mirrored { IN_A_ROW - 1 - column } else { column };
        let corner = whole.min + vec2(column as f32 * (wide + GAP), line as f32 * (one + GAP));
        let place = rect(corner.x, corner.y, wide, one);
        ground(ui, place);
        let response = button(ui, hand.name, place, false);
        let inner = rect(place.min.x + AROUND, place.min.y + AROUND, wide - 2.0 * AROUND, high);
        let then = Set::of(hand, &now);
        small::desktop(ui, here, inner, is_dark, &then.bars);
        let is_this = is == Some(number);
        let part = ui.ctx.animate(response.id.with("part"), f32::from(u8::from(is_this)), Motion::SMOOTH);
        let accent = ui.ctx.theme.accent.fade(part);
        ui.painter().stroke(place, 12.0, 2.0, accent);
        let name = hand.title(&here.desktop.words);
        let text = layout(ui, &name, &TextStyle::new(14.0).weight(Weight::Semibold).max_lines(1), Some(wide - 24.0));
        let ink = ui.surface.text();
        let left = if here.is_mirrored { place.max.x - 12.0 - text.size.x } else { place.min.x + 12.0 };
        ui.painter().text(vec2(left, place.max.y - 0.5 * (NAME + text.size.y)), &text, ink);
        ui.describe(|| AccessNode::new(response.id, Role::Radio, place, name.as_str()).toggled(is_this));
        if response.clicked && !is_this {
            // Whoever tries one after the other still gets back to the first.
            if is.is_none() || hands::before().is_none() {
                keep(&now);
            }
            take(here, &then);
        }
    }
    if let Some(is) = is {
        let note = here.say(HANDS[is].note);
        here.note(ui, &note);
    }
}

fn keep(now: &Set) {
    if let Err(error) = hands::remember(now) {
        complain!("plumora-settings: there is no way back to the keys from before: {error}");
    }
}

fn take(here: &mut Here, then: &Set) {
    for (name, is) in then.written() {
        here.set_written(name, is);
    }
}

/// Says whether somebody wants it.
fn preview(ui: &mut Ui, here: &mut Here, now: &Set, then: &Set) -> bool {
    let place = ui.allocate(vec2(ui.available_width(), 170.0));
    ground(ui, place);
    let screen = place.shrink(12.0);
    let wide = (screen.height() * 16.0 / 9.0).min(screen.width());
    let screen = alovira::Rect::from_center_size(screen.center(), vec2(wide, screen.height()));
    let is_dark = here.desktop.settings.get(&DARK);
    small::desktop(ui, here, screen, is_dark, &then.bars);
    ui.space(BETWEEN - ui.spacing);
    let mut is_wanted = false;
    ui.keyed("changes", |ui| {
        card(ui, here, |ui, here| {
            let name = here.say("This is what changes");
            row(ui, here, &name, "", |ui, here| {
                is_wanted = ui.prominent_button(&*here.say("Use it")).clicked;
            });
            if now.moves_buttons(then) {
                let (name, other) = (here.say("Buttons of the windows"), here.say("On the other side"));
                fact(ui, here, &name, &other);
            }
            for (name, before, after) in now.differs(then) {
                let keys = |keys: Option<&str>| keys.map_or_else(|| "—".to_string(), shown);
                // It goes from the left to the right for all, as keys do.
                let change = format!("\u{2066}{}\u{2069}  ⇒  \u{2066}{}\u{2069}", keys(before), keys(after));
                row(ui, here, &here.say(name), "", |ui, _| amount(ui, &change));
            }
        });
    });
    is_wanted
}
