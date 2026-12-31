//! Going from one button to the next with the arrows.

use std::cell::RefCell;
use std::rc::Rc;

use alovira::input::Key;
use alovira::{Id, Rect, Response, Ui};

/// What can have the focus, with whether it needs the arrows to the sides for itself.
type Spot = (Id, Rect, bool);

/// Only with a program that wants it.
#[derive(Clone, Default)]
struct Spots(Rc<RefCell<Option<Vec<Spot>>>>);

fn spots(ui: &mut Ui) -> Spots {
    let id = Id::new("arrows");
    ui.ctx.try_get(id).unwrap_or_else(|| {
        let spots = Spots::default();
        ui.ctx.set(id, spots.clone());
        spots
    })
}

/// From now on this can be reached with the arrows. A [`button`](crate::button) always can. A slider moves with those to
/// the sides itself.
pub fn spot(ui: &mut Ui, response: &Response, is_slider: bool) {
    if let Some(all) = &mut *spots(ui).0.borrow_mut() {
        all.push((response.id, response.rect, is_slider));
    }
}

/// Call it before everything else is drawn. Then the arrows go to what was there in the last picture.
pub fn follow_arrows(ui: &mut Ui) {
    let all = spots(ui).0.replace(Some(Vec::new())).unwrap_or_default();
    let own = ui.ctx.focus().and_then(|focus| all.iter().find(|(id, ..)| *id == focus)).copied();
    let is_slider = own.is_some_and(|(_, _, is_slider)| is_slider);
    let mut keys = vec![(Key::Up, (0.0, -1.0)), (Key::Down, (0.0, 1.0))];
    if !is_slider {
        keys.extend([(Key::Left, (-1.0, 0.0)), (Key::Right, (1.0, 0.0))]);
    }
    let mut at = own;
    for (key, way) in keys {
        while ui.ctx.input.take_key(key) {
            at = match at {
                Some(from) => next(&all, from, way).or(at),
                None => all.first().copied(),
            };
        }
    }
    if let Some((id, ..)) = at.filter(|at| own.is_none_or(|own| own.0 != at.0)) {
        ui.ctx.move_focus_to(id);
    }
}

/// The nearest one on this way. What lies beside the way counts less.
fn next(all: &[Spot], (own, from, _): Spot, (x, y): (f32, f32)) -> Option<Spot> {
    let far = |(_, to, _): &Spot| {
        let along =
            if x == 0.0 { y * (to.center().y - from.center().y) } else { x * (to.center().x - from.center().x) };
        let gap = |(a, b): (f32, f32), (c, d): (f32, f32)| (c - b).max(a - d).max(0.0);
        let (wide, high) =
            (gap((from.min.x, from.max.x), (to.min.x, to.max.x)), gap((from.min.y, from.max.y), (to.min.y, to.max.y)));
        let (on, beside) = if x == 0.0 { (high, wide) } else { (wide, high) };
        (along > 1.0 && (on > 0.0 || beside == 0.0)).then_some(on + 3.0 * beside + 0.01 * along)
    };
    let others = all.iter().filter(|(id, ..)| *id != own).filter_map(|to| Some((far(to)?, *to)));
    others.min_by(|(one, _), (other, _)| one.total_cmp(other)).map(|(_, to)| to)
}

#[cfg(test)]
mod tests {
    use alovira::{Id, rect};

    use super::{Spot, next};

    #[test]
    fn the_arrows_go_to_what_the_eye_would_choose() {
        // Two beside each other, a wide one below them, and a column at the right.
        let places =
            [(0.0, 0.0, 90.0), (100.0, 0.0, 90.0), (0.0, 50.0, 190.0), (300.0, 0.0, 90.0), (300.0, 50.0, 90.0)];
        let all: Vec<Spot> = places
            .iter()
            .enumerate()
            .map(|(at, (x, y, wide))| (Id::new(at), rect(*x, *y, *wide, 40.0), false))
            .collect();
        let go =
            |from: usize, way| next(&all, all[from], way).map(|(id, ..)| all.iter().position(|it| it.0 == id).unwrap());
        let (up, down, left, right) = ((0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0));
        assert_eq!([go(0, right), go(0, down), go(0, left), go(0, up)], [Some(1), Some(2), None, None]);
        assert_eq!([go(1, down), go(1, right), go(2, right), go(4, left)], [Some(2), Some(3), Some(4), Some(2)]);
        assert_eq!([go(3, down), go(3, left), go(4, up)], [Some(4), Some(1), Some(3)]);
        assert!(matches!(go(2, up), Some(0 | 1)));
    }
}
