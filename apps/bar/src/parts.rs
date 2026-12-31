//! Where the parts of a bar stand: at its start, in its middle and at its end.

use plumora_look::settings::Part;

/// Between two parts, unless there is a line or a space already.
const BETWEEN: f32 = 4.0;
/// Between two of the three groups at least.
const APART: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub part: Part,
    pub start: f32,
    pub long: f32,
}

/// `length` says how long a part is that has so much room at most. The programs come last: they take what the others
/// leave. A part for which there is no room is not there, nor is one without a length.
pub fn arrange(groups: &[Vec<Part>; 3], long: f32, mut length: impl FnMut(Part, f32) -> f32) -> Vec<Placed> {
    let mut all: Vec<Vec<(Part, f32)>> = Vec::new();
    for parts in groups {
        let parts = parts.iter().map(|part| (*part, length_without_programs(*part, long, &mut length)));
        all.push(parts.filter(|(part, own)| *part == Part::Programs || *own > 0.0).collect());
    }
    let groups_there = all.iter().filter(|group| !group.is_empty()).count();
    let taken: f32 =
        all.iter().map(|group| long_of(group)).sum::<f32>() + APART * groups_there.saturating_sub(1) as f32;
    for (part, own) in all.iter_mut().flatten().filter(|(part, _)| *part == Part::Programs) {
        *own = length(*part, (long - taken).max(0.0));
    }
    let [first, middle, last] = [0, 1, 2].map(|group| long_of(&all[group]));
    let end = long - last;
    let begin = if first > 0.0 { first + APART } else { 0.0 };
    let until = if last > 0.0 { end - APART } else { long } - middle;
    let middle = ((long - middle) / 2.0).min(until).max(begin);
    let mut placed: Vec<Placed> = Vec::new();
    for (group, start) in all.iter().zip([0.0, middle, end]) {
        let mut at = start;
        for (place, (part, own)) in group.iter().enumerate() {
            at += if place > 0 { between(group[place - 1].0, *part) } else { 0.0 };
            let free = placed.last().map_or(0.0, |last| last.start + last.long);
            if at >= free && at + own <= long + 0.5 {
                placed.push(Placed { part: *part, start: at, long: *own });
            }
            at += own;
        }
    }
    placed
}

fn length_without_programs(part: Part, long: f32, length: &mut impl FnMut(Part, f32) -> f32) -> f32 {
    if part == Part::Programs { 0.0 } else { length(part, long) }
}

fn long_of(group: &[(Part, f32)]) -> f32 {
    let gaps: f32 = group.windows(2).map(|two| between(two[0].0, two[1].0)).sum();
    gaps + group.iter().map(|(_, long)| long).sum::<f32>()
}

fn between(one: Part, other: Part) -> f32 {
    if one.repeats() || other.repeats() { 0.0 } else { BETWEEN }
}

#[cfg(test)]
mod tests {
    use plumora_look::settings::Part::{self, Clock, Line, Overview, Programs, Start, Tray};

    use super::{Placed, arrange};

    /// The programs would like 300, and all others are as long as here.
    fn length(part: Part, most: f32) -> f32 {
        match part {
            Programs => most.min(300.0),
            Line => 16.0,
            Tray => 0.0,
            Clock => 100.0,
            _ => 44.0,
        }
    }

    fn starts(placed: &[Placed]) -> Vec<(Part, f32)> {
        placed.iter().map(|one| (one.part, one.start)).collect()
    }

    #[test]
    fn each_group_has_its_place() {
        let placed = arrange(&[vec![Start, Overview, Line, Programs], vec![], vec![Clock]], 1000.0, length);
        assert_eq!(starts(&placed), [(Start, 0.0), (Overview, 48.0), (Line, 92.0), (Programs, 108.0), (Clock, 900.0)]);
        assert_eq!(placed[3].long, 300.0);
        let placed = arrange(&[vec![Start], vec![Programs], vec![Clock]], 1000.0, length);
        assert_eq!(starts(&placed), [(Start, 0.0), (Programs, 350.0), (Clock, 900.0)]);
        assert_eq!(arrange(&Default::default(), 1000.0, length), []);
    }

    #[test]
    fn the_programs_take_what_the_others_leave() {
        let placed = arrange(&[vec![Start, Programs], vec![], vec![Clock]], 300.0, length);
        assert_eq!((placed[1].start, placed[1].long, placed[2].start), (48.0, 140.0, 200.0));
        // The middle makes room for both ends.
        let placed = arrange(&[vec![Start, Overview], vec![Clock], vec![Overview, Start, Clock]], 420.0, length);
        assert_eq!(placed[2].start, 112.0);
    }

    #[test]
    fn a_part_with_nothing_in_it_leaves_no_gap() {
        let placed = arrange(&[vec![Start], vec![Tray], vec![Tray, Clock]], 1000.0, length);
        assert_eq!(starts(&placed), [(Start, 0.0), (Clock, 900.0)]);
    }

    #[test]
    fn what_has_no_room_is_not_there() {
        let placed = arrange(&[vec![Start, Overview], vec![], vec![Clock]], 120.0, length);
        assert_eq!(starts(&placed), [(Start, 0.0), (Overview, 48.0)]);
        assert_eq!(arrange(&[vec![Start], vec![], vec![Clock]], 20.0, length), []);
    }
}
