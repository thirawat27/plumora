//! Where the screens stand. They keep their places beside each other when one of them becomes larger, smaller or goes.

use plumora_surface::{Monitor, side_by_side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    pub fn of(word: &str) -> Option<Self> {
        match word {
            "left-of" => Some(Self::Left),
            "right-of" => Some(Self::Right),
            "above" => Some(Self::Above),
            "below" => Some(Self::Below),
            _ => None,
        }
    }
}

/// How much room it takes, in points. One that is off needs none.
fn room(monitor: &Monitor) -> (i32, i32) {
    let Some(mode) = monitor.mode.filter(|_| monitor.is_on) else { return (0, 0) };
    let (wide, high) = monitor.modes[mode].size;
    let (wide, high) = if monitor.turns % 2 == 1 { (high, wide) } else { (wide, high) };
    let points = |pixels: u32| (f64::from(pixels) / monitor.scale).ceil() as i32;
    (points(wide), points(high))
}

/// Its right and its lower edge.
fn ends(monitor: &Monitor) -> (i32, i32) {
    let (wide, high) = room(monitor);
    (monitor.place.0 + wide, monitor.place.1 + high)
}

/// The same screens, with this one as it is wanted.
pub fn with(all: &[Monitor], place: usize, wanted: Monitor) -> Vec<Monitor> {
    let mut new = all.to_vec();
    let was = &all[place];
    new[place] = wanted;
    if !was.is_on && new[place].is_on {
        // It is new among the others, and may not have been used since the login.
        new[place].mode = new[place].mode.or_else(|| best(&new[place]));
        let right = all.iter().filter(|monitor| monitor.is_on).map(|monitor| ends(monitor).0).max();
        new[place].place = (right.unwrap_or(0), 0);
        return settled(new);
    }
    let (old, now) = (ends(was), ends(&new[place]));
    for (number, monitor) in new.iter_mut().enumerate().filter(|(number, _)| *number != place) {
        if all[number].place.0 >= old.0 {
            monitor.place.0 += now.0 - old.0;
        }
        if all[number].place.1 >= old.1 {
            monitor.place.1 += now.1 - old.1;
        }
    }
    settled(new)
}

/// The same screens, with this one at a side of another one.
pub fn beside(all: &[Monitor], place: usize, side: Side, other: usize) -> Vec<Monitor> {
    // First it goes, and the others close the gap.
    let mut new = with(all, place, Monitor { is_on: false, ..all[place].clone() });
    new[place].is_on = true;
    let (wide, high) = room(&new[place]);
    let (at, end) = (new[other].place, ends(&new[other]));
    let others = new.iter_mut().enumerate().filter(|(number, _)| *number != place).map(|(_, monitor)| monitor);
    // Then those behind that edge make room for it.
    let to = match side {
        Side::Right => {
            others.filter(|monitor| monitor.place.0 >= end.0).for_each(|monitor| monitor.place.0 += wide);
            (end.0, at.1)
        }
        Side::Left => {
            others.filter(|monitor| monitor.place.0 >= at.0).for_each(|monitor| monitor.place.0 += wide);
            at
        }
        Side::Below => {
            others.filter(|monitor| monitor.place.1 >= end.1).for_each(|monitor| monitor.place.1 += high);
            (at.0, end.1)
        }
        Side::Above => {
            others.filter(|monitor| monitor.place.1 >= at.1).for_each(|monitor| monitor.place.1 += high);
            at
        }
    };
    new[place].place = to;
    settled(new)
}

fn best(monitor: &Monitor) -> Option<usize> {
    let best = monitor.modes.iter().position(|mode| mode.is_best);
    best.or((!monitor.modes.is_empty()).then_some(0))
}

/// The first one begins at 0, and the list is in the order of their places. Two can never show the same: then all of them
/// stand in a row.
fn settled(mut all: Vec<Monitor>) -> Vec<Monitor> {
    let on = || all.iter().filter(|monitor| monitor.is_on);
    let first = (on().map(|it| it.place.0).min().unwrap_or(0), on().map(|it| it.place.1).min().unwrap_or(0));
    for monitor in all.iter_mut().filter(|monitor| monitor.is_on) {
        monitor.place = (monitor.place.0 - first.0, monitor.place.1 - first.1);
    }
    let is_over = |one: &Monitor, other: &Monitor| {
        let (ends_one, ends_other) = (ends(one), ends(other));
        one.place.0 < ends_other.0
            && other.place.0 < ends_one.0
            && one.place.1 < ends_other.1
            && other.place.1 < ends_one.1
    };
    let on: Vec<&Monitor> = all.iter().filter(|monitor| monitor.is_on).collect();
    if on.iter().enumerate().any(|(number, one)| on[..number].iter().any(|other| is_over(one, other))) {
        all.sort_by_key(|monitor| (!monitor.is_on, monitor.place));
        side_by_side(&mut all);
    }
    all
}
