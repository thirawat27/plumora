//! What is seen: the time, who is asked and for what, and around it whoever else could log in.

use alovira::input::Key;
use alovira::{Rect, Ui, rect};
use plumora_look::door::{Card, Question, clock, dim};
use plumora_look::surface::Layer;
use plumora_look::words::Words;
use plumora_look::{Answer, Desktop, DoorKeys, follow_arrows};

use crate::asked::{self, Stand, Told, Why};
use crate::bar;
use crate::shown::{Does, Shown, Who};

/// Between the parts.
const SPACE: f32 = 14.0;

pub fn show(ui: &mut Ui, desktop: &mut Desktop, layer: &Layer, keys: &mut DoorKeys, shown: &mut Shown) -> Option<Does> {
    dim(ui);
    let has_menu = shown.menu.is_some();
    let is_open = keys.is_open(layer.screen);
    let all = ui.reachable(!has_menu, |ui| {
        if !is_open {
            let place = bar::keys_place(ui, desktop, shown);
            let ink = ui.surface.text();
            keys.button(ui, place, ink, layer.screen, desktop);
        }
        keys.show(ui, layer.screen, desktop)
    });
    let desktop = &*desktop;
    // Nothing behind a menu hears of keys and clicks. One beside it only closes it.
    let (does, buttons) = ui.reachable(!has_menu, |ui| {
        if !has_menu {
            follow_arrows(ui);
        }
        let back = if has_menu { None } else { escape(ui, shown) };
        // What lies around the card gives way to the keyboard.
        let is_open = keys.is_open(layer.screen);
        let (corners, buttons) =
            if is_open { (None, [bar::NOWHERE; 2]) } else { bar::corners(ui, desktop, layer, shown) };
        let below = if is_open { 0.0 } else { bar::HIGH };
        let bottom = rect(all.min.x, all.min.y, all.width(), all.height() - below);
        let others = if is_open { 0.0 } else { bar::high_of_others(shown) };
        let room = rect(bottom.min.x, bottom.min.y, bottom.width(), bottom.height() - others);
        let (answered, card) = Card::show(ui, desktop, room, |card| fill(card, shown));
        let above = rect(all.min.x, all.min.y, all.width(), card.min.y - all.min.y);
        clock(ui, desktop, above, &[]);
        let row = rect(all.min.x, card.max.y + SPACE, all.width(), others);
        let other = if is_open { None } else { bar::others(ui, desktop, row, shown) };
        (back.or(corners).or(answered).or(other), buttons)
    });
    // The click that has just opened one does not close it.
    does.or_else(|| if has_menu { menu(ui, desktop, layer, shown, &buttons) } else { None })
}

/// One step back: what was typed, and then the name of somebody who is not in the list.
fn escape(ui: &mut Ui, shown: &mut Shown) -> Option<Does> {
    if !ui.ctx.input.take_key(Key::Escape) {
        return None;
    }
    if !shown.asked.is_busy() && !shown.asked.typed.is_empty() {
        plumora_base::forget(std::mem::take(&mut shown.asked.typed));
        return Some(Does::Changes);
    }
    (matches!(shown.who, Who::Other(_)) && !shown.people.is_empty()).then_some(Does::Person(0))
}

fn menu(ui: &mut Ui, desktop: &Desktop, layer: &Layer, shown: &mut Shown, buttons: &[Rect; 2]) -> Option<Does> {
    let (_, menu) = shown.menu.as_mut().filter(|(screen, _)| *screen == layer.screen)?;
    let popup = menu.popup();
    let place = bar::above(ui.area(), popup.around, popup.size);
    let id = ui.name("menu");
    let is_from_right = desktop.words.is_from_right();
    let answer = ui.at(id, place, |ui| menu.draw(ui, is_from_right).1).inner;
    // The click that has opened it is over by now, unless it was this one.
    let is_beside = |at| !place.contains(at) && !buttons.iter().any(|button| button.contains(at));
    let input = &ui.ctx.input;
    let is_beside = input.pressed && input.pointer.is_some_and(is_beside);
    let is_again = input.pressed && !is_beside && input.pointer.is_some_and(|at| !place.contains(at));
    match answer {
        Answer::Open if !is_beside && !is_again => None,
        Answer::Open | Answer::Closed => {
            shown.menu = None;
            Some(Does::Changes)
        }
        Answer::Chosen(does) => {
            shown.menu = None;
            Some(does)
        }
    }
}

/// Who is asked, and for what.
fn fill(card: &mut Card, shown: &mut Shown) -> Option<Does> {
    let words = &card.desktop.words;
    let name = match &shown.who {
        Who::Person(number) => shown.people.get(*number).map_or("", |person| &person.name),
        Who::Other(name) if name.is_empty() => words.say("Somebody else"),
        Who::Other(name) => name,
    };
    card.person(shown.picture(), name);
    // Whoever is new here begins with the field.
    let id = card.ui.name("turn");
    let is_new = card.ui.ctx.get::<u32>(id) != shown.turn;
    card.ui.ctx.set(id, shown.turn);
    let asked = &mut shown.asked;
    let hint = question(words, asked.question.as_ref().map(|(question, _)| question));
    let question = Question {
        name: &hint,
        is_secret: asked.is_secret(),
        is_checked: asked.is_busy(),
        is_alone: is_new,
        sees: Some(&mut shown.sees),
    };
    let before = asked.typed.len();
    let is_given = card.field(question, &mut asked.typed);
    let has_typed = before != asked.typed.len();
    for (note, is_wrong) in notes(words, shown) {
        card.note(&note, is_wrong);
    }
    card.typing();
    is_given.then_some(Does::Answer).or(has_typed.then_some(Does::Changes))
}

fn question(words: &Words, question: Option<&asked::Question>) -> String {
    use crate::asked::Question::{Login, NewAgain, NewPassword, OldPassword, Other, Password};
    match question {
        Some(Login) => words.say("Name").to_string(),
        Some(Password) | None => words.say("Password").to_string(),
        Some(OldPassword) => words.say("Old password").to_string(),
        Some(NewPassword) => words.say("New password").to_string(),
        Some(NewAgain) => words.say("New password again").to_string(),
        Some(Other(text)) => text.clone(),
    }
}

/// The lines below the field, with whether something is wrong.
fn notes(words: &Words, shown: &Shown) -> Vec<(String, bool)> {
    let mut notes = Vec::new();
    let mut say = |text: &str, is_wrong: bool| notes.push((text.to_string(), is_wrong));
    if let Some(way) = shown.not_left {
        say(words.say(way.failed()), true);
    }
    match &shown.asked.told {
        Some(Told::Finger) => say(words.say("Or use your fingerprint."), false),
        Some(Told::WrongFinger) => say(words.say("That was not the right finger. Try again."), true),
        Some(Told::Expired) => say(words.say("Your password has expired. Choose a new one."), true),
        Some(Told::NotTheSame) => say(words.say("The new passwords are not the same. Try again."), true),
        Some(Told::Other { text, is_wrong }) => say(text, *is_wrong),
        None => {}
    }
    match &shown.asked.stand {
        Stand::Asks => {}
        Stand::Checks => say(words.say("One moment…"), false),
        Stand::Wrong => say(words.say("That was not right. Try again."), true),
        Stand::Open => say(words.say("No password is needed. Press Enter to log in."), false),
        Stand::Begins => say(words.say("The desktop is starting…"), false),
        Stand::Refused(why) => {
            say(words.say(refused(why)), true);
            if let Why::NotBegun(text) | Why::Other(text) = why {
                say(text, false);
            }
        }
    }
    if shown.sessions.is_empty() && shown.asked.stand != Stand::Refused(Why::NoSession) {
        notes.push((words.say(refused(&Why::NoSession)).to_string(), true));
    }
    notes
}

fn refused(why: &Why) -> &'static str {
    use plumora_look::words::to_say;
    match why {
        Why::Expired => to_say(
            "Your password has expired. Log in on a console with Ctrl+Alt+F3 to choose a new one, then come back.",
        ),
        Why::Ended => to_say("This account has expired. Ask whoever looks after this computer."),
        Why::NotAllowed => to_say("This account may not log in here now."),
        Why::Gone => to_say(
            "The login service does not answer. Press Enter to try again, or log in on a console with Ctrl+Alt+F3.",
        ),
        Why::NoSession => to_say("There is no desktop on this computer that could be started."),
        Why::NotBegun(_) => to_say("The desktop could not be started. Choose another one, or try again."),
        Why::Other(_) => to_say("This did not work. Press Enter to try again."),
    }
}
