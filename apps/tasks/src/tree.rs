//! The processes below those that have started them.

use std::collections::{HashMap, HashSet};

use crate::columns::Column;
use crate::rows::{Key, Row, Step, compare, is_wanted};

/// Those that nobody has started, or whose parent is gone, stand at the beginning of a line. What was folded keeps to itself
/// what is below it, but nothing that was looked for stays hidden.
pub fn tree(rows: Vec<Row>, folded: &HashSet<Key>, order: (Column, bool), wanted: &str) -> Vec<Row> {
    let mut places: Vec<usize> = (0..rows.len()).collect();
    places.sort_by(|one, other| compare(&rows[*one], &rows[*other], order));
    let parents = parents(&rows, &places);
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); rows.len()];
    for at in places.iter().copied() {
        if let Some(parent) = parents[at] {
            kids[parent].push(at);
        }
    }
    let looks = !wanted.trim().is_empty();
    let is_found: Vec<bool> = rows.iter().map(|row| is_wanted(row, wanted)).collect();
    let (mut stays, mut below) = (is_found.clone(), vec![0_usize; rows.len()]);
    for at in 0..rows.len() {
        let mut above = parents[at];
        while let Some(parent) = above {
            stays[parent] |= is_found[at];
            below[parent] += 1;
            above = parents[parent];
        }
    }
    let mut left: Vec<Option<Row>> = rows.into_iter().map(Some).collect();
    let mut all = Vec::new();
    // The last one is the next one.
    let firsts = places.iter().copied().filter(|at| parents[*at].is_none() && stays[*at]);
    let mut next: Vec<(usize, Vec<bool>)> = firsts.rev().map(|at| (at, Vec::new())).collect();
    while let Some((at, goes_on)) = next.pop() {
        let Some(mut row) = left[at].take() else { continue };
        let is_open = looks || !folded.contains(&row.key);
        if is_open {
            let shown: Vec<usize> = kids[at].iter().copied().filter(|kid| stays[*kid]).collect();
            for (number, kid) in shown.iter().enumerate().rev() {
                let steps = goes_on.iter().copied().chain([number + 1 < shown.len()]).collect();
                next.push((*kid, steps));
            }
        }
        row.step = Some(Step { goes_on, below: below[at], is_open, is_beside: !is_found[at] });
        all.push(row);
    }
    all
}

/// Where the parent of each one is. The numbers are read one after the other, and one that is used again in the meantime can
/// make a ring. That is cut where somebody comes to it first, so that everybody is in the tree once.
fn parents(rows: &[Row], places: &[usize]) -> Vec<Option<usize>> {
    let of = |row: &Row| row.more.as_ref().map(|more| (more.id, more.parent));
    let by_id: HashMap<u32, usize> = rows.iter().enumerate().filter_map(|(at, row)| Some((of(row)?.0, at))).collect();
    let mut parents: Vec<Option<usize>> = rows.iter().map(|row| by_id.get(&of(row)?.1).copied()).collect();
    // Those from which the way leads to somebody without a parent.
    let mut is_sound = vec![false; rows.len()];
    for start in places.iter().copied() {
        let (mut way, mut at) = (HashSet::from([start]), start);
        while let Some(parent) = parents[at].filter(|_| !is_sound[at]) {
            if !way.insert(parent) {
                // It is in the ring, and at the beginning of a line from now on.
                parents[parent] = None;
                break;
            }
            at = parent;
        }
        way.into_iter().for_each(|at| is_sound[at] = true);
    }
    parents
}

/// Which row the keys to the sides lead to, or what they fold and unfold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    Fold(Key),
    Unfold(Key),
    Go(Key),
}

/// Back closes what is open, and goes to the one above otherwise.
pub fn back(rows: &[Row], from: &Key) -> Option<Way> {
    let at = rows.iter().position(|row| row.key == *from)?;
    let step = rows[at].step.as_ref()?;
    if step.below > 0 && step.is_open {
        return Some(Way::Fold(from.clone()));
    }
    let depth = step.goes_on.len();
    let above = rows[..at].iter().rev().find(|row| row.step.as_ref().is_some_and(|step| step.goes_on.len() < depth))?;
    Some(Way::Go(above.key.clone()))
}

/// On opens what is closed, and goes to the first one below it otherwise.
pub fn on(rows: &[Row], from: &Key) -> Option<Way> {
    let at = rows.iter().position(|row| row.key == *from)?;
    let step = rows[at].step.as_ref().filter(|step| step.below > 0)?;
    if !step.is_open {
        return Some(Way::Unfold(from.clone()));
    }
    let next = rows
        .get(at + 1)
        .filter(|next| next.step.as_ref().is_some_and(|next| next.goes_on.len() > step.goes_on.len()))?;
    Some(Way::Go(next.key.clone()))
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
