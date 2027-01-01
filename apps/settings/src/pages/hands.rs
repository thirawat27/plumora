//! Bars and keys that belong together, to choose in one go.

use alovira::{ComboBox, Ui, Widgets, vec2};
use plumora_base::complain;
use plumora_look::settings::DARK;
use plumora_look::words::to_say;

use crate::hands::{self, HANDS, Set};
use crate::here::Here;
use crate::keys::shown;
use crate::rows::{BETWEEN, amount, card, fact, ground, row};
use crate::small;

pub const HAND: &str = to_say("Bars and keys together");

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
        let name = here.say("Arrangement");
        let note = looks.or(is).map(|place| here.say(HANDS[place].note)).unwrap_or_default();
        row(ui, here, &name, &note, |ui, here| {
            // Those of somebody who has chosen their own are none of them.
            let mut names: Vec<String> = HANDS.iter().map(|hand| here.say(hand.name)).collect();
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
