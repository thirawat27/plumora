//! Where each screen and window lies that can be chosen.

use alovira::{Rect, Vec2, rect, vec2};
use plumora_look::Desktop;
use plumora_look::surface::{CastOf, ScreenId, Window};
use plumora_look::words::to_say;

use crate::sources::name_of;

const BETWEEN: f32 = 12.0;
pub const HEADING: f32 = 30.0;
/// Below the picture, on a card.
pub const NAME: f32 = 38.0;
/// How much wider than high a picture is, and what is over and below it on a card.
const WIDER: f32 = 16.0 / 9.0;
const AROUND: f32 = NAME + 12.0;
/// So few have one row without headings.
const FEW: usize = 3;

/// Where everything lies that can be chosen, from the corner where lines begin.
pub struct Cards {
    pub headings: Vec<(f32, &'static str)>,
    pub screens: Vec<(ScreenId, String, Rect)>,
    pub windows: Vec<(Window, Rect)>,
    pub one: Vec2,
    pub high: f32,
}

impl Cards {
    /// `room` is how high they can be without rolling.
    pub fn of((screens, windows): (bool, bool), desktop: &Desktop, wide: f32, room: f32) -> Self {
        let screens = if screens { desktop.screens.len() } else { 0 };
        let windows = if windows { desktop.windows.len() } else { 0 };
        let is_few = screens + windows <= FEW;
        // Two beside each other are as large as they can be.
        let columns = if is_few {
            (screens + windows).max(2)
        } else {
            (((wide + BETWEEN) / (200.0 + BETWEEN)).floor() as usize).max(1)
        };
        let one = ((wide - (columns - 1) as f32 * BETWEEN) / columns as f32).floor();
        // Where there is little room, a few are seen as a whole.
        let one = if is_few { one.min(((room - AROUND) * WIDER).floor() + 16.0) } else { one };
        let one = vec2(one, ((one - 16.0) / WIDER + AROUND).round());
        let mut own = Self { headings: Vec::new(), screens: Vec::new(), windows: Vec::new(), one, high: 0.0 };
        let mut places = Vec::new();
        if is_few && screens + windows > 0 {
            // One alone lies in the middle.
            let first = 0.5 * (wide + BETWEEN - (screens + windows) as f32 * (one.x + BETWEEN));
            let place = |at: usize| rect(first + at as f32 * (one.x + BETWEEN), 0.0, one.x, one.y).shrink(1.0);
            places.extend((0..screens + windows).map(place));
            own.high = one.y;
        } else {
            let parts = [(screens, to_say("Whole screens")), (windows, to_say("Windows"))];
            // The windows would be out of sight below the screens, so they follow them in the same row.
            let is_low = room < 2.0 * one.y;
            let parts = if is_low { vec![(screens + windows, "")] } else { parts.to_vec() };
            for (count, heading) in parts {
                if count == 0 {
                    continue;
                }
                let top = if own.high > 0.0 { own.high + 16.0 } else { 0.0 };
                if !heading.is_empty() {
                    own.headings.push((top, heading));
                }
                let top = if heading.is_empty() { top } else { top + HEADING - 4.0 };
                let place = |at: usize| {
                    let (row, column) = ((at / columns) as f32, (at % columns) as f32);
                    rect(column * (one.x + BETWEEN), top + row * (one.y + BETWEEN), one.x, one.y).shrink(1.0)
                };
                places.extend((0..count).map(place));
                own.high = top + count.div_ceil(columns) as f32 * (one.y + BETWEEN) - BETWEEN;
            }
        }
        let mut places = places.into_iter();
        if screens > 0 {
            let name = |id: ScreenId| name_of(desktop, CastOf::Screen(id));
            let all = desktop.screens.iter().zip(places.by_ref());
            own.screens = all.map(|(screen, place)| (screen.id, name(screen.id), place)).collect();
        }
        if windows > 0 {
            own.windows = desktop.windows.iter().cloned().zip(places).collect();
        }
        own
    }
}

#[cfg(test)]
mod tests {
    use plumora_look::Desktop;
    use plumora_look::surface::{Screen, ScreenId, Window};

    use super::Cards;

    fn cards(windows: usize, room: f32) -> Cards {
        let mut desktop = Desktop::new(&[]);
        desktop.screens = vec![Screen { id: ScreenId::default(), name: "eDP-1".into(), size: None }];
        desktop.windows = vec![Window::default(); windows];
        Cards::of((true, true), &desktop, 680.0, room)
    }

    #[test]
    fn a_few_are_seen_as_a_whole_on_a_low_screen() {
        for windows in 0..3 {
            let (large, small) = (cards(windows, 400.0), cards(windows, 180.0));
            assert!(large.high >= small.high && small.high <= 180.0, "{}", small.high);
            let places = |all: &Cards| all.windows.iter().map(|(_, place)| *place).chain([all.screens[0].2]).collect();
            for all in [large, small] {
                let places: Vec<alovira::Rect> = places(&all);
                let first = places.iter().map(|place| place.min.x).fold(f32::MAX, f32::min);
                let last = places.iter().map(|place| place.max.x).fold(0.0, f32::max);
                assert!(first >= 0.0 && (first - (680.0 - last)).abs() < 2.0, "they lie in the middle");
            }
        }
    }

    #[test]
    fn windows_are_in_sight_on_a_low_screen() {
        let (high, low) = (cards(7, 400.0), cards(7, 180.0));
        assert_eq!((high.headings.len(), low.headings.len()), (2, 0));
        assert!(high.windows[0].1.min.y > high.screens[0].2.max.y);
        assert!(low.windows[0].1.min.y == low.screens[0].2.min.y && low.windows[1].1.max.y <= 180.0);
    }
}
