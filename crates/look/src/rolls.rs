//! What can be scrolled. The bar lies beside it and never on it, and what goes on beyond an edge fades out there.

use alovira::{Rect, Scroll, vec2};

/// How thick the bar is while nobody touches it.
const BAR: f32 = 4.0;
/// Over how much of it something fades.
const FADE: f32 = 14.0;

/// Where to put an area, and the area itself, so that everything in it is in this place. `beside` is the room that is
/// free at each of its sides, and the bar goes along the middle of that.
pub fn rolls(place: Rect, beside: f32) -> (Rect, Scroll) {
    let area = Rect::from_center_size(place.center(), place.size() + vec2(2.0 * beside, 0.0));
    let inset = (0.5 * (beside - BAR)).max(0.0);
    (area, Scroll::vertical().content_width(place.width()).bar_inset(inset).fade(FADE, FADE))
}

#[cfg(test)]
mod tests {
    use alovira::{rect, vec2};

    use super::rolls;

    #[test]
    fn the_bar_gets_room_at_both_sides() {
        let place = rect(100.0, 20.0, 300.0, 200.0);
        let (area, _) = rolls(place, 16.0);
        assert_eq!((area.min, area.size()), (vec2(84.0, 20.0), vec2(332.0, 200.0)));
        assert_eq!(rolls(place, 0.0).0, place);
    }
}
