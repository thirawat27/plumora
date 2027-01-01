//! What the menus of the desktop have, and what they do.

use plumora_look::settings::Thing;
use plumora_look::words::{Words, to_say};
use plumora_look::{Before, Choice, Item};

use super::files::Order;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Open,
    /// The desktop itself, in the program for files.
    OpenFolder,
    Cut,
    Copy,
    Paste,
    Rename,
    /// Of a shortcut: its name, its icon and what it opens.
    Change,
    Trash,
    NewFolder,
    NewShortcut,
    /// Another menu.
    Orders,
    Ground,
    Things,
    Sort(Order),
    /// Puts one of the things there, or takes it away.
    Turn(Thing),
    NewNote,
    Undo,
    Redo,
    Settings,
}

/// What can be done with the one icon that is chosen, and with none of several.
#[derive(Clone, Copy, Debug, Default)]
pub struct Can {
    pub rename: bool,
    pub change: bool,
}

/// Of icons that are chosen.
pub fn of_icons(words: &Words, can: Can) -> Vec<Item<Does>> {
    let one = |text, does| Item::choice(words.say(text), does);
    let mut all = vec![
        one(to_say("Open"), Does::Open),
        one(to_say("Open the folder it is in"), Does::OpenFolder),
        Item::Line,
        one(to_say("Cut"), Does::Cut),
        one(to_say("Copy"), Does::Copy),
    ];
    // The name of a program is changed with the rest of its shortcut.
    if can.rename || !can.change {
        all.push(only_if(one(to_say("Rename"), Does::Rename), can.rename));
    }
    if can.change {
        all.push(one(to_say("Change the shortcut"), Does::Change));
    }
    all.extend([Item::Line, one(to_say("Move to the trash"), Does::Trash)]);
    all
}

/// What there is beside the icons.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ground {
    pub has_folder: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// On the screen with the things.
    pub has_things: bool,
}

pub fn of_ground(words: &Words, ground: Ground) -> Vec<Item<Does>> {
    let one = |text, does| Item::choice(words.say(text), does);
    let mut all = Vec::new();
    if ground.has_folder {
        let orders = Choice { opens: true, ..plain(words.say("Sort by"), Does::Orders) };
        all.extend([one(to_say("New folder"), Does::NewFolder), one(to_say("New shortcut"), Does::NewShortcut)]);
        all.extend([one(to_say("Paste"), Does::Paste), Item::Choice(orders), Item::Line]);
    }
    // Without the folder there are still the things.
    if ground.has_folder || ground.has_things && (ground.can_undo || ground.can_redo) {
        all.push(only_if(one(to_say("Undo"), Does::Undo), ground.can_undo));
        all.push(only_if(one(to_say("Redo"), Does::Redo), ground.can_redo));
        all.push(Item::Line);
    }
    if ground.has_folder {
        all.push(one(to_say("Open the folder of the desktop"), Does::OpenFolder));
    }
    if ground.has_things {
        let things = plain(words.say("Things on the desktop"), Does::Things);
        all.push(Item::Choice(Choice { opens: true, ..things }));
    }
    all.push(one(to_say("Wallpaper and desktop"), Does::Settings));
    all
}

pub fn of_orders(words: &Words) -> Vec<Item<Does>> {
    let back = Choice { before: Some(Before::Back), ..plain(words.say("Sort by"), Does::Ground) };
    let mut all = vec![Item::Choice(back), Item::Line];
    for (text, order) in
        [(to_say("Name"), Order::Name), (to_say("Kind"), Order::Kind), (to_say("Last change"), Order::Time)]
    {
        all.push(Item::choice(words.say(text), Does::Sort(order)));
    }
    all
}

/// Of one of the things.
pub fn of_thing(words: &Words, thing: Thing) -> Vec<Item<Does>> {
    let one = |text, does| Item::choice(words.say(text), does);
    let away = one(to_say("Remove from the desktop"), Does::Turn(thing));
    vec![away, Item::Line, one(to_say("Wallpaper and desktop"), Does::Settings)]
}

/// Something that can be there: what it is called, and whether it is there.
pub struct Offer {
    pub thing: Thing,
    pub text: String,
    pub is_there: bool,
    /// There is no room for it.
    pub is_off: bool,
}

/// What can be there, and then whether there can be one more note.
pub fn of_things(words: &Words, (offers, one_more): (Vec<Offer>, bool)) -> Vec<Item<Does>> {
    let back = Choice { before: Some(Before::Back), ..plain(words.say("Things on the desktop"), Does::Ground) };
    let mut all = vec![Item::Choice(back), Item::Line];
    let (notes, others): (Vec<_>, Vec<_>) = offers.into_iter().partition(|offer| offer.thing.is_note());
    let item = |Offer { thing, text, is_there, is_off }| {
        let before = Some(Before::Check(is_there));
        Item::Choice(Choice { before, is_off, ..plain(&text, Does::Turn(thing)) })
    };
    all.extend(others.into_iter().map(item));
    all.push(Item::Line);
    all.extend(notes.into_iter().map(item));
    all.push(only_if(Item::choice(words.say("New note"), Does::NewNote), one_more));
    all
}

fn plain(text: &str, does: Does) -> Choice<Does> {
    Choice { text: text.into(), before: None, is_off: false, opens: false, does }
}

fn only_if(item: Item<Does>, can: bool) -> Item<Does> {
    match item {
        Item::Choice(choice) => Item::Choice(Choice { is_off: !can, ..choice }),
        line @ Item::Line => line,
    }
}
