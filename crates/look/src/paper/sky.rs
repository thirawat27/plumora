//! A sky that follows the time of the day.

use std::time::Duration;

/// The time between two pictures of it.
pub const NEXT: Duration = Duration::from_secs(60);
const MINUTES: u32 = 10;

/// At these hours the sky has these colors, from above to the ground. Between two of them it changes slowly.
const HOURS: [(f32, [u32; 3]); 9] = [
    (0.0, [0x0B1030, 0x1A2150, 0x343A73]),
    (4.5, [0x11173D, 0x2C2F69, 0x5B4F8E]),
    (6.0, [0x4A5FA8, 0xB58BB8, 0xFFB48A]),
    (8.0, [0x5C9BE6, 0x9CC6F5, 0xE4EEFA]),
    (12.0, [0x3F86E0, 0x7FB6F2, 0xCFE5FB]),
    (16.0, [0x4B86D8, 0x92B9EE, 0xF3E3D3]),
    (18.2, [0x3E4C9B, 0xC2708F, 0xFFA45E]),
    (20.0, [0x171C4B, 0x39366F, 0x74588F]),
    (24.0, [0x0B1030, 0x1A2150, 0x343A73]),
];

/// The sky stays the same within one.
pub(super) fn part_of_day((hour, minute): (i8, i8)) -> u32 {
    let minutes = u32::from(hour.unsigned_abs()) * 60 + u32::from(minute.unsigned_abs());
    minutes.min(24 * 60 - 1) / MINUTES
}

fn colors(hour: f32) -> [String; 3] {
    let next = HOURS.iter().position(|(at, _)| *at > hour).unwrap_or(HOURS.len() - 1).max(1);
    let ((from, first), (to, second)) = (HOURS[next - 1], HOURS[next]);
    let far = ((hour - from) / (to - from)).clamp(0.0, 1.0);
    let mixed = |one: u32, other: u32, shift: u32| {
        let part = |color: u32| (color >> shift & 0xFF) as f32;
        (part(one) + (part(other) - part(one)) * far).round() as u32
    };
    std::array::from_fn(|at| {
        let [red, green, blue] = [16, 8, 0].map(|shift| mixed(first[at], second[at], shift));
        format!("#{red:02x}{green:02x}{blue:02x}")
    })
}

/// In the night there are stars, and between six and six there is a sun.
pub(super) fn drawing(part: u32) -> String {
    let hour = (part * MINUTES) as f32 / 60.0;
    let [above, middle, below] = colors(hour);
    let night = if hour < 12.0 { (6.0 - hour) / 1.5 } else { (hour - 18.5) / 1.5 }.clamp(0.0, 1.0);
    let mut stars = String::new();
    if night > 0.0 {
        // Always at the same places, and anywhere.
        let mut last = 7_u32;
        let mut any = |most: u32| {
            last = last.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (last >> 16) % most
        };
        for _ in 0..170 {
            let (x, y, size) = (any(1600), any(640), any(12) + 5);
            let seen = night * (1.0 - y as f32 / 700.0) * (0.4 + size as f32 / 28.0);
            stars += &format!("<circle cx='{x}' cy='{y}' r='{}' opacity='{seen:.2}'/>", size as f32 / 10.0);
        }
    }
    let day = (hour - 6.0) / 12.0;
    let sun = if (-0.03..=1.03).contains(&day) {
        let (x, y) = (200.0 + 1200.0 * day, 760.0 - 580.0 * (day * std::f32::consts::PI).sin());
        format!(
            "<circle cx='{x:.0}' cy='{y:.0}' r='420' fill='url(#shine)'/><circle cx='{x:.0}' cy='{y:.0}' r='46' fill='#fff8e6'/>"
        )
    } else {
        String::new()
    };
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='900'><defs>\
         <linearGradient id='sky' x2='0' y2='1'><stop stop-color='{above}'/><stop offset='.55' stop-color='{middle}'/>\
         <stop offset='1' stop-color='{below}'/></linearGradient><radialGradient id='shine'>\
         <stop stop-color='#fff3cf' stop-opacity='.7'/><stop offset='.3' stop-color='#fff3cf' stop-opacity='.22'/>\
         <stop offset='1' stop-color='#fff3cf' stop-opacity='0'/></radialGradient></defs>\
         <path d='M0 0h1600v900H0z' fill='url(#sky)'/><g fill='#fff'>{stars}</g>{sun}</svg>"
    )
}

#[cfg(test)]
mod tests {
    use super::{colors, drawing, part_of_day};

    #[test]
    fn the_sky_changes_every_ten_minutes_and_comes_back() {
        assert_eq!((part_of_day((0, 9)), part_of_day((0, 10)), part_of_day((23, 59))), (0, 1, 143));
        assert_eq!(colors(0.0), colors(24.0));
        assert_eq!(colors(12.0)[0], "#3f86e0");
        let (night, noon) = (drawing(0), drawing(72));
        assert!(night.contains("opacity='0.") && !night.contains("shine)"));
        assert!(!noon.contains("opacity='0.") && noon.contains("shine)"));
    }
}
