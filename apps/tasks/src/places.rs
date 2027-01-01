//! The menu that says on which processors a program may run.

use std::collections::BTreeSet;

use alovira::{Rect, Ui};
use plumora_busy::{Look, Process, allow, allowed, every_processor, is_ours, processors};
use plumora_look::surface::Side;
use plumora_look::words::{Words, to_say};
use plumora_look::{Answer, Before, Choice, Item, Menu, Popup};

use crate::rows::{Key, processes_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    All,
    /// By its number, as the kernel counts them.
    One(usize),
    Nothing,
}

#[derive(Default)]
pub struct Places {
    /// All that there are.
    all: Vec<usize>,
    open: Option<(Key, Menu<Does>)>,
    /// Which one was looked at last, and on which ones it may run.
    known: Option<(Key, u64, BTreeSet<usize>)>,
    /// Why it could not be done, and for which one.
    failed: Option<(Key, String)>,
}

impl Places {
    /// Whether there is anything to choose.
    pub fn has_some(&mut self) -> bool {
        if self.all.is_empty() {
            self.all = processors();
        }
        self.all.len() > 1
    }

    /// What there is to say about the one that is chosen: where it runs if that is not everywhere, or what went wrong.
    pub fn said(&mut self, (number, look): (u64, &Look), key: &Key, name: &str, words: &Words) -> Option<String> {
        if let Some((_, why)) = self.failed.as_ref().filter(|(of, _)| of == key) {
            return Some(why.clone());
        }
        if self.known.as_ref().is_none_or(|(of, at, _)| of != key || *at != number) {
            self.known = Some((key.clone(), number, together(&processes_of(look, key))));
        }
        let (.., now) = self.known.as_ref()?;
        let count = self.all.iter().filter(|number| now.contains(number)).count();
        let values = [("name", name), ("count", &count.to_string()), ("all", &self.all.len().to_string())];
        let is_less = count > 0 && count < self.all.len();
        is_less.then(|| words.fill("{name} runs on {count} of {all} processors until it ends", &values))
    }

    /// Right after a click on what is there.
    pub fn open(
        &mut self,
        ui: &mut Ui,
        (around, side): (Rect, Side),
        (look, key, name): (&Look, &Key, &str),
        words: &Words,
    ) {
        self.failed = None;
        let processes = processes_of(look, key);
        if !processes.iter().all(|process| is_ours(process)) {
            let why =
                words.fill("{name} belongs to somebody else, who alone can choose its processors", &[("name", name)]);
            self.failed = Some((key.clone(), why));
            return;
        }
        let items = items(&self.all, &together(&processes), words);
        self.open = Some((key.clone(), Menu::new(ui, (None, side), around, items)));
    }

    pub fn popup(&self) -> Option<Popup> {
        self.open.as_ref().map(|(_, menu)| menu.popup())
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// It stays open, as there can be many to choose.
    pub fn draw(&mut self, ui: &mut Ui, look: Option<&Look>, words: &Words) -> plumora_look::surface::Look {
        let Some((key, mut menu)) = self.open.take() else { return Default::default() };
        let (shown, answer) = menu.draw(ui, words.is_from_right());
        let does = match answer {
            Answer::Closed => return shown,
            Answer::Open => Does::Nothing,
            Answer::Chosen(does) => does,
        };
        if let Some(look) = look.filter(|_| does != Does::Nothing) {
            let processes = processes_of(look, &key);
            let wanted = after(&together(&processes), &self.all, does);
            self.known = None;
            if let Err(error) = processes.iter().try_for_each(|process| allow(process, &wanted)) {
                self.failed =
                    Some((key, words.fill("The processors stay as they are: {why}", &[("why", &error.to_string())])));
                return shown;
            }
            menu.fill(ui, items(&self.all, &together(&processes), words));
            ui.ctx.request_repaint();
        }
        self.open = Some((key, menu));
        shown
    }
}

/// Where at least one of them may run.
fn together(processes: &[&Process]) -> BTreeSet<usize> {
    processes.iter().filter_map(|process| allowed(process)).flatten().collect()
}

fn is_everywhere(now: &BTreeSet<usize>, all: &[usize]) -> bool {
    all.iter().all(|number| now.contains(number))
}

/// Where they may run when this was chosen. There is always one left.
fn after(now: &BTreeSet<usize>, all: &[usize], does: Does) -> BTreeSet<usize> {
    let mut next: BTreeSet<usize> = all.iter().copied().filter(|number| now.contains(number)).collect();
    match does {
        // Whoever wants only a few of many does not have to take them away one by one.
        Does::All if is_everywhere(now, all) => next = all.iter().take(1).copied().collect(),
        Does::All => return every_processor(),
        Does::One(number) if next.len() > 1 && next.contains(&number) => _ = next.remove(&number),
        Does::One(number) => _ = next.insert(number),
        Does::Nothing => {}
    }
    if is_everywhere(&next, all) { every_processor() } else { next }
}

fn items(all: &[usize], now: &BTreeSet<usize>, words: &Words) -> Vec<Item<Does>> {
    let check = |text: String, is_on, does| {
        Item::Choice(Choice { text, before: Some(Before::Check(is_on)), is_off: false, opens: false, does })
    };
    // People count from one.
    let one = |(place, number): (usize, &usize)| {
        let text = words.fill("Processor {number}", &[("number", &(place + 1).to_string())]);
        check(text, now.contains(number), Does::One(*number))
    };
    let note = words.say(to_say("Until the program ends")).to_string();
    let note = Choice { text: note, before: None, is_off: true, opens: false, does: Does::Nothing };
    let first = check(words.say("All processors").to_string(), is_everywhere(now, all), Does::All);
    [Item::Choice(note), first, Item::Line].into_iter().chain(all.iter().enumerate().map(one)).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use plumora_busy::every_processor;
    use plumora_look::words::{Language, Words};
    use plumora_look::{Before, Item};

    use super::{Does, after, items};

    /// The second one is off.
    const ALL: [usize; 3] = [0, 2, 3];

    #[test]
    fn one_is_always_left() {
        let of = |now: &[usize], does| after(&now.iter().copied().collect(), &ALL, does);
        let set = |all: &[usize]| all.iter().copied().collect::<BTreeSet<usize>>();
        assert_eq!(of(&ALL, Does::One(2)), set(&[0, 3]));
        assert_eq!(of(&[0, 3], Does::One(2)), every_processor());
        assert_eq!((of(&[3], Does::One(3)), of(&[3], Does::One(0))), (set(&[3]), set(&[0, 3])));
        assert_eq!((of(&ALL, Does::All), of(&[3], Does::All)), (set(&[0]), every_processor()));
    }

    #[test]
    fn the_menu_shows_where_it_runs() {
        let words = Words::of(Language::from_locale("C"));
        let checks = |now: &[usize]| -> Vec<(String, bool)> {
            let items = items(&ALL, &now.iter().copied().collect(), &words);
            let checks = items.into_iter().filter_map(|item| match item {
                Item::Choice(choice) => match choice.before {
                    Some(Before::Check(is_on)) => Some((choice.text, is_on)),
                    _ => None,
                },
                Item::Line => None,
            });
            checks.collect()
        };
        let all = checks(&[2]);
        assert_eq!(all[0], ("All processors".into(), false));
        assert_eq!(all[2], ("Processor 2".into(), true));
        assert_eq!((all.len(), all[3].1), (4, false));
        assert!(checks(&ALL).iter().all(|(_, is_on)| *is_on));
    }
}
