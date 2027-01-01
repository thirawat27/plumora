//! What the menus of this window show: for a program or process, for the columns, and for how often it looks.

use plumora_busy::{How, can_rank};
use plumora_look::words::{Words, to_say};
use plumora_look::{Before, Choice, Item, Menu};

use crate::columns::{ALL, Column};
use crate::kept::EVERY;
use crate::list::rank_name;
use crate::rows::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Nothing,
    /// Everything that is known of it.
    About,
    End(How),
    /// Where it stands among the others.
    Ranks,
    Rank(i32),
    /// On which processors it runs.
    Places,
    CopyLine,
    CopyNumber,
    /// Back to the menu of the row.
    Row,
    Every(u64),
    Rest,
    Tree,
    Columns,
    Column(Column),
    /// As many columns as there is room for.
    Usual,
    Options,
}

/// What a menu belongs to.
pub enum Of {
    /// The row as it was when the menu opened.
    Row(Box<Row>),
    /// The button at the top.
    Options,
    /// The names of the columns.
    Columns,
}

pub struct Open {
    pub of: Of,
    pub menu: Menu<Does>,
}

/// What can be done with a program or a process.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Can {
    pub end: bool,
    /// This window would not go on by itself.
    pub pause: bool,
    pub is_paused: bool,
    pub place: bool,
    pub has_line: bool,
    pub is_process: bool,
}

/// How it can come before others or after them. The last place of all is hardly ever what somebody wants.
const RANKS: [i32; 4] = [-5, 0, 5, 10];

fn choice(text: &str, can: bool, does: Does) -> Item<Does> {
    Item::Choice(Choice { text: text.into(), before: None, is_off: !can, opens: false, does })
}

fn opens(text: &str, can: bool, does: Does) -> Item<Does> {
    Item::Choice(Choice { text: text.into(), before: None, is_off: !can, opens: true, does })
}

fn mark(text: String, before: Before, can: bool, does: Does) -> Item<Does> {
    Item::Choice(Choice { text, before: Some(before), is_off: !can, opens: false, does })
}

pub fn of_row(can: Can, words: &Words) -> Vec<Item<Does>> {
    let mut items = vec![choice(words.say("Details"), true, Does::About), Item::Line];
    items.extend([
        opens(words.say("Priority"), true, Does::Ranks),
        opens(words.say("Processors…"), can.place, Does::Places),
        Item::Line,
        choice(words.say("Copy the command line"), can.has_line, Does::CopyLine),
    ]);
    if can.is_process {
        items.push(choice(words.say("Copy the number"), true, Does::CopyNumber));
    }
    items.push(Item::Line);
    items.extend(of_end(can, words));
    items
}

/// The short one that only ends something, or lets it wait.
pub fn of_end(can: Can, words: &Words) -> Vec<Item<Does>> {
    let (pause, how) =
        if can.is_paused { (words.say("Let it go on"), How::GoesOn) } else { (words.say("Let it pause"), How::Pauses) };
    vec![
        choice(pause, can.pause, Does::End(how)),
        choice(words.say("End"), can.end, Does::End(How::Asks)),
        choice(words.say("End at once"), can.end, Does::End(How::AtOnce)),
    ]
}

/// `now` is the place that all of its processes have, if it is the same one. `first` is the best that may be given.
pub fn of_ranks(now: Option<i32>, first: i32, is_ours: bool, words: &Words) -> Vec<Item<Does>> {
    let from = now.unwrap_or(0);
    let mut items = vec![mark(words.say("Priority").into(), Before::Back, true, Does::Row), Item::Line];
    let mut is_all = true;
    for nice in RANKS {
        let can = is_ours && can_rank(from, nice, first);
        is_all &= can;
        let is_on = now.is_some_and(|now| rank_name(now) == rank_name(nice));
        items.push(mark(words.say(rank_name(nice)).into(), Before::Radio(is_on), can, Does::Rank(nice)));
    }
    if !is_all {
        let why =
            if is_ours { to_say("Only administrators can raise it") } else { to_say("It belongs to somebody else") };
        items.extend([Item::Line, choice(words.say(why), false, Does::Nothing)]);
    }
    items
}

/// The same numbers as in the menu, such as `0.5`.
pub fn seconds(every: u64) -> String {
    (every as f64 / 1000.0).to_string()
}

/// `tree` is whether the processes stand as a tree, where that makes sense.
pub fn of_options(every: u64, rests: bool, tree: Option<bool>, words: &Words) -> Vec<Item<Does>> {
    let mut items = vec![choice(words.say("The numbers change"), false, Does::Nothing)];
    for one in EVERY {
        let text = words.fill("Every {seconds} s", &[("seconds", &seconds(one))]);
        items.push(mark(text, Before::Radio(!rests && one == every), true, Does::Every(one)));
    }
    items.push(mark(words.say("Not now (Space)").into(), Before::Radio(rests), true, Does::Rest));
    if let Some(is_tree) = tree {
        let text = words.say("As a tree (F5)").to_string();
        items.extend([Item::Line, mark(text, Before::Check(is_tree), true, Does::Tree)]);
        items.push(opens(words.say("Columns"), true, Does::Columns));
    }
    items
}

/// `shown` are those of now.
pub fn of_columns(shown: &[Column], is_usual: bool, has_back: bool, words: &Words) -> Vec<Item<Does>> {
    let mut items = Vec::new();
    if has_back {
        items.extend([mark(words.say("Columns").into(), Before::Back, true, Does::Options), Item::Line]);
    }
    let text = words.say("As many as there is room for").to_string();
    items.extend([mark(text, Before::Check(is_usual), true, Does::Usual), Item::Line]);
    let of = |column: Column| {
        let text = words.say(column.name()).to_string();
        mark(text, Before::Check(shown.contains(&column)), true, Does::Column(column))
    };
    items.extend(ALL.into_iter().map(of));
    items
}

#[cfg(test)]
mod tests {
    use plumora_busy::How;
    use plumora_look::words::{Language, Words};
    use plumora_look::{Before, Item};

    use super::{Can, Does, of_columns, of_options, of_ranks, of_row};
    use crate::columns::{ALL, USUAL};

    /// What can be chosen, and what is marked.
    fn seen(items: Vec<Item<Does>>) -> (Vec<Does>, Vec<Does>) {
        let (mut can, mut on) = (Vec::new(), Vec::new());
        for item in items {
            if let Item::Choice(choice) = item {
                if matches!(choice.before, Some(Before::Check(true) | Before::Radio(true))) {
                    on.push(choice.does);
                }
                if !choice.is_off {
                    can.push(choice.does);
                }
            }
        }
        (can, on)
    }

    fn words() -> Words {
        Words::of(Language::from_locale("C"))
    }

    #[test]
    fn nobody_can_end_what_is_needed() {
        let can = seen(of_row(Can { is_process: true, ..Can::default() }, &words())).0;
        assert_eq!(can, [Does::About, Does::Ranks, Does::CopyNumber]);
        let all = Can { end: true, pause: true, is_paused: true, ..Can::default() };
        let can = seen(of_row(all, &words())).0;
        let ends = [Does::End(How::GoesOn), Does::End(How::Asks), Does::End(How::AtOnce)];
        assert_eq!(can[2..], ends);
    }

    #[test]
    fn who_may_not_raise_it_hears_why() {
        let of = |now, first, is_ours| seen(of_ranks(now, first, is_ours, &words()));
        let usual = of(Some(0), 20, true);
        assert_eq!(usual, (vec![Does::Row, Does::Rank(0), Does::Rank(5), Does::Rank(10)], vec![Does::Rank(0)]));
        assert_eq!(of_ranks(Some(0), 20, true, &words()).len(), 8);
        // Without a word about it when everything can be chosen.
        assert_eq!(of_ranks(Some(0), -20, true, &words()).len(), 6);
        assert_eq!(of(Some(15), 20, true), (vec![Does::Row], vec![Does::Rank(10)]));
        assert_eq!(of(Some(0), 20, false).0, [Does::Row]);
        assert!(of(None, 0, true).1.is_empty());
    }

    #[test]
    fn the_menus_show_how_it_is() {
        let (can, on) = seen(of_options(500, false, Some(true), &words()));
        assert_eq!((on, can.last()), (vec![Does::Every(500), Does::Tree], Some(&Does::Columns)));
        assert_eq!(seen(of_options(500, true, None, &words())).1, [Does::Rest]);
        let (can, on) = seen(of_columns(&USUAL, true, true, &words()));
        assert_eq!((can.len(), on.len()), (ALL.len() + 2, USUAL.len() + 1));
    }
}
