use std::collections::HashSet;

use plumora_busy::Need;

use super::{Way, back, on, tree};
use crate::columns::Column;
use crate::rows::{Key, More, Row, Sign};

const BY_NUMBER: (Column, bool) = (Column::Id, false);

fn key(id: u32) -> Key {
    Key::Process(id, 7)
}

fn row((id, parent, memory): (u32, u32, u64)) -> Row {
    Row {
        key: key(id),
        name: format!("p{id}."),
        note: String::new(),
        sign: Sign::Desktop,
        need: Need { memory, ..Need::default() },
        spent: None,
        can_end: true,
        more: Some(More { id, parent, ..More::default() }),
        step: None,
    }
}

/// `1 [2 3]` as `1 -2 -3`, and a `+` after one that is folded.
fn shown(all: &[(u32, u32, u64)], folded: &[u32], order: (Column, bool), wanted: &str) -> String {
    let folded: HashSet<Key> = folded.iter().map(|id| key(*id)).collect();
    let rows = tree(all.iter().copied().map(row).collect(), &folded, order, wanted);
    let of = |row: &Row| {
        let (step, id) = (row.step.as_ref().unwrap(), row.more.as_ref().unwrap().id);
        let beside = if step.is_beside { "?" } else { "" };
        let more = if step.below > 0 && !step.is_open { "+" } else { "" };
        format!("{}{id}{beside}{more}", "-".repeat(step.goes_on.len()))
    };
    rows.iter().map(of).collect::<Vec<_>>().join(" ")
}

const ALL: [(u32, u32, u64); 6] = [(1, 0, 1), (2, 0, 9), (10, 1, 5), (11, 1, 8), (12, 10, 50), (13, 10, 60)];

#[test]
fn children_stand_below_their_parents() {
    assert_eq!(shown(&ALL, &[], BY_NUMBER, ""), "1 -10 --12 --13 -11 2");
    // Only those on the same step are sorted.
    assert_eq!(shown(&ALL, &[], (Column::Memory, false), ""), "2 1 -11 -10 --13 --12");
    assert_eq!(shown(&ALL, &[], (Column::Memory, true), ""), "1 -10 --12 --13 -11 2");
    assert_eq!(shown(&[], &[], BY_NUMBER, ""), "");
}

#[test]
fn the_lines_go_on_to_the_next_one() {
    let rows = tree(ALL.into_iter().map(row).collect(), &HashSet::new(), BY_NUMBER, "");
    let steps: Vec<_> = rows.iter().map(|row| row.step.clone().unwrap()).collect();
    assert_eq!((steps[1].goes_on.as_slice(), steps[1].below), (&[true][..], 2));
    assert_eq!((steps[2].goes_on.as_slice(), steps[3].goes_on.as_slice()), (&[true, true][..], &[true, false][..]));
    assert_eq!((steps[4].goes_on.as_slice(), steps[0].below), (&[false][..], 4));
}

#[test]
fn what_is_folded_hides_what_is_below() {
    assert_eq!(shown(&ALL, &[10], BY_NUMBER, ""), "1 -10+ -11 2");
    assert_eq!(shown(&ALL, &[1, 10], BY_NUMBER, ""), "1+ 2");
    // One without any below it, and one that is not there any more.
    assert_eq!(shown(&ALL, &[11, 99], BY_NUMBER, ""), "1 -10 --12 --13 -11 2");
}

#[test]
fn what_was_looked_for_keeps_its_parents() {
    assert_eq!(shown(&ALL, &[], BY_NUMBER, "p12."), "1? -10? --12");
    // Although somebody has folded it.
    assert_eq!(shown(&ALL, &[1], BY_NUMBER, "P13"), "1? -10? --13");
    assert_eq!(shown(&ALL, &[], BY_NUMBER, "p10."), "1? -10");
    assert_eq!(shown(&ALL, &[], BY_NUMBER, "nothing"), "");
}

#[test]
fn nobody_is_lost_in_a_ring() {
    assert_eq!(shown(&[(5, 99, 1), (6, 5, 1)], &[], BY_NUMBER, ""), "5 -6");
    assert_eq!(shown(&[(5, 5, 1)], &[], BY_NUMBER, ""), "5");
    assert_eq!(shown(&[(5, 7, 1), (6, 5, 1), (7, 6, 1)], &[], BY_NUMBER, ""), "5 -6 --7");
    let beside = shown(&[(3, 6, 1), (5, 7, 1), (6, 5, 1), (7, 6, 1)], &[], BY_NUMBER, "");
    let mut numbers: Vec<&str> = beside.split(' ').map(|one| one.trim_start_matches('-')).collect();
    numbers.sort_unstable();
    assert_eq!(numbers, ["3", "5", "6", "7"], "{beside}");
}

#[test]
fn a_long_row_of_children_is_no_trouble() {
    let all: Vec<_> = (1..3000).map(|id| (id, id - 1, 1)).collect();
    let rows = tree(all.into_iter().map(row).collect(), &HashSet::new(), BY_NUMBER, "");
    assert_eq!((rows.len(), rows[2998].step.as_ref().unwrap().goes_on.len()), (2999, 2998));
}

#[test]
fn the_keys_fold_and_go() {
    let folded = HashSet::from([key(10)]);
    let rows = tree(ALL.into_iter().map(row).collect(), &folded, BY_NUMBER, "");
    assert_eq!(back(&rows, &key(1)), Some(Way::Fold(key(1))));
    assert_eq!((back(&rows, &key(10)), back(&rows, &key(11))), (Some(Way::Go(key(1))), Some(Way::Go(key(1)))));
    assert_eq!((back(&rows, &key(2)), back(&rows, &key(99))), (None, None));
    assert_eq!((on(&rows, &key(10)), on(&rows, &key(1))), (Some(Way::Unfold(key(10))), Some(Way::Go(key(10)))));
    assert_eq!(on(&rows, &key(11)), None);
}
