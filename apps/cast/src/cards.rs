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
    pub fn of((screens, windows): (bool, bool), desktop: &Desktop, wide: f32) -> Self {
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
        let one = vec2(one, (0.5625 * (one - 16.0) + NAME + 12.0).round());
        let mut own = Self { headings: Vec::new(), screens: Vec::new(), windows: Vec::new(), one, high: 0.0 };
        let mut places = Vec::new();
        if is_few && screens + windows > 0 {
            // One alone lies in the middle.
            let first = 0.5 * (columns - screens - windows) as f32 * (one.x + BETWEEN);
            let place = |at: usize| rect(first + at as f32 * (one.x + BETWEEN), 0.0, one.x, one.y).shrink(1.0);
            places.extend((0..screens + windows).map(place));
            own.high = one.y;
        } else {
            for (count, heading) in [(screens, to_say("Whole screens")), (windows, to_say("Windows"))] {
                if count == 0 {
                    continue;
                }
                let top = if own.high > 0.0 { own.high + 16.0 } else { 0.0 };
                own.headings.push((top, heading));
                let top = top + HEADING - 4.0;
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
