//! The order of the programs on the bars. Somebody pulls a button to where it belongs.

use alovira::{Id, Response};

use crate::entries::Entry;

/// So far the pointer goes before a click becomes a pull.
const FAR: f32 = 6.0;

/// The same on all bars.
#[derive(Default)]
pub struct Order {
    pull: Option<Pull>,
    /// Of the programs that are only there with their windows, as far as somebody has changed it.
    others: Vec<String>,
    /// The programs that are always there, before and after they were changed. It counts until the settings say so.
    changed: Option<(Vec<String>, Vec<String>)>,
}

struct Pull {
    /// Which button it is, on which bar.
    button: Id,
    program: String,
    is_chosen: bool,
    /// Where the pointer took the button, from its start.
    hold: f32,
    /// Where the pointer went down, along the bar.
    from: f32,
    /// The middle of the button then.
    middle: f32,
    /// Where the pointer is. Nothing as long as it may be a click.
    at: Option<f32>,
    /// The programs of its kind as they stand now.
    order: Vec<String>,
}

/// What the pointer does with a button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pulled {
    No,
    Now,
    /// It was let go, which is no click. With the new order, if it is one of the programs that are always there.
    LetGo(Option<Vec<String>>),
}

impl Order {
    /// Brings the programs that are always there into their order.
    pub fn sort_chosen(&mut self, chosen: Vec<String>) -> Vec<String> {
        if let Some(pull) = self.pull.as_ref().filter(|pull| pull.is_chosen && pull.at.is_some()) {
            return sorted(chosen, &pull.order);
        }
        match &self.changed {
            Some((before, after)) if *before == chosen => after.clone(),
            _ => {
                self.changed = None;
                chosen
            }
        }
    }

    /// Brings windows into the order of the programs that are not always there. Those that are new come last.
    pub fn sort_others<T>(&self, windows: &mut [(T, String)]) {
        let pull = self.pull.as_ref().filter(|pull| !pull.is_chosen && pull.at.is_some());
        let order = pull.map_or(&self.others, |pull| &pull.order);
        windows.sort_by_key(|(_, program)| place_in(order, program));
    }

    /// Where a button begins that is being pulled.
    pub fn place(&self, button: Id) -> Option<f32> {
        let pull = self.pull.as_ref().filter(|pull| pull.button == button)?;
        Some(pull.at? - pull.hold)
    }

    /// Has to be told of every button after it is shown at `start`, and where the pointer is along the bar. `row` has all
    /// buttons with their middles.
    pub fn follow(
        &mut self,
        (button, response): (Id, &Response),
        (entry, start): (&Entry, f32),
        at: f32,
        row: &[(&Entry, f32)],
    ) -> Pulled {
        if response.pressed {
            let order = programs(row, entry.is_chosen);
            let (program, is_chosen) = (entry.program.clone(), entry.is_chosen);
            self.pull = Some(Pull {
                button,
                program,
                is_chosen,
                hold: at - start,
                from: at,
                middle: middle_of(row, entry),
                at: None,
                order,
            });
        }
        let Some(pull) = self.pull.as_mut().filter(|pull| pull.button == button) else { return Pulled::No };
        if !response.held {
            return self.let_go().map_or(Pulled::No, Pulled::LetGo);
        }
        if pull.at.is_none() && (at - pull.from).abs() < FAR {
            return Pulled::No;
        }
        pull.at = Some(at);
        pull.order = moved(&middles(row, pull.is_chosen), &pull.program, at - pull.from + pull.middle);
        Pulled::Now
    }

    /// Nothing if it was not pulled. Otherwise the new order, if it is one of the programs that are always there.
    fn let_go(&mut self) -> Option<Option<Vec<String>>> {
        let pull = self.pull.take().filter(|pull| pull.at.is_some())?;
        if !pull.is_chosen {
            self.others = pull.order;
            return Some(None);
        }
        Some(Some(pull.order))
    }

    /// The settings were asked for another order.
    pub fn change(&mut self, before: Vec<String>, after: Vec<String>) {
        self.changed = Some((before, after));
    }
}

fn place_in(order: &[String], program: &str) -> usize {
    order.iter().position(|it| it == program).unwrap_or(order.len())
}

pub fn sorted(mut programs: Vec<String>, order: &[String]) -> Vec<String> {
    programs.sort_by_key(|program| place_in(order, program));
    programs
}

/// Of one kind, each once.
fn programs(row: &[(&Entry, f32)], is_chosen: bool) -> Vec<String> {
    middles(row, is_chosen).into_iter().map(|(program, _)| program.to_string()).collect()
}

fn middle_of(row: &[(&Entry, f32)], entry: &Entry) -> f32 {
    row.iter().find(|(it, _)| *it == entry).map_or(0.0, |(_, middle)| *middle)
}

/// The programs of one kind, each with the middle of all its buttons.
fn middles<'a>(row: &[(&'a Entry, f32)], is_chosen: bool) -> Vec<(&'a str, f32)> {
    let mut all: Vec<(&str, f32, f32)> = Vec::new();
    for (entry, middle) in row.iter().filter(|(entry, _)| entry.is_chosen == is_chosen) {
        match all.last_mut() {
            Some((program, _, last)) if *program == entry.program => *last = *middle,
            _ => all.push((&entry.program, *middle, *middle)),
        }
    }
    all.into_iter().map(|(program, first, last)| (program, (first + last) / 2.0)).collect()
}

/// The order after one program has gone to `middle`.
fn moved(middles: &[(&str, f32)], program: &str, middle: f32) -> Vec<String> {
    let others = middles.iter().filter(|(other, _)| *other != program);
    let before = others.clone().filter(|(_, other)| *other < middle).count();
    let mut order: Vec<String> = others.map(|(other, _)| other.to_string()).collect();
    order.insert(before, program.to_string());
    order
}

#[cfg(test)]
mod tests {
    use alovira::Id;
    use plumora_look::surface::WindowId;

    use super::{Order, Pull, middles, moved, sorted};
    use crate::entries::Entry;

    fn names(all: &str) -> Vec<String> {
        all.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn a_button_goes_where_it_is_pulled() {
        let row = [("a", 20.0), ("b", 70.0), ("c", 120.0)];
        assert_eq!(moved(&row, "a", 20.0), names("a b c"));
        assert_eq!(moved(&row, "a", 71.0), names("b a c"));
        assert_eq!(moved(&row, "a", 900.0), names("b c a"));
        assert_eq!(moved(&row, "c", -5.0), names("c a b"));
    }

    #[test]
    fn the_windows_of_a_program_go_together() {
        let entry = |program: &str, is_chosen, window| Entry {
            program: program.into(),
            is_chosen,
            windows: vec![WindowId(window)],
        };
        let all = [entry("a", true, 1), entry("a", true, 2), entry("b", true, 3), entry("c", false, 4)];
        let row: Vec<(&Entry, f32)> = all.iter().zip([10.0, 20.0, 30.0, 40.0]).collect();
        assert_eq!(middles(&row, true), [("a", 15.0), ("b", 30.0)]);
        assert_eq!(middles(&row, false), [("c", 40.0)]);
    }

    #[test]
    fn what_was_changed_stays_until_the_settings_say_it() {
        let mut order = Order::default();
        order.change(names("a b c"), names("b a c"));
        assert_eq!(order.sort_chosen(names("a b c")), names("b a c"));
        assert_eq!(order.sort_chosen(names("b a c")), names("b a c"));
        // From now on the settings count again.
        assert_eq!(order.sort_chosen(names("a b c")), names("a b c"));
    }

    #[test]
    fn others_keep_the_order_that_somebody_gave_them() {
        let pull = |order| Pull {
            button: Id::new("x"),
            program: "c".into(),
            is_chosen: false,
            hold: 0.0,
            from: 0.0,
            middle: 0.0,
            at: Some(1.0),
            order,
        };
        let mut order = Order { pull: Some(pull(names("c a"))), ..Order::default() };
        let mut windows = [(1, "a".into()), (2, "new".into()), (3, "c".into()), (4, "a".into())];
        order.sort_others(&mut windows);
        assert_eq!(windows.each_ref().map(|(window, _)| *window), [3, 1, 4, 2]);
        assert_eq!(order.let_go(), Some(None));
        windows.reverse();
        order.sort_others(&mut windows);
        assert_eq!(windows.each_ref().map(|(window, _)| *window), [3, 4, 1, 2]);
        assert_eq!((order.let_go(), sorted(names("a b"), &names("b"))), (None, names("b a")));
    }
}
