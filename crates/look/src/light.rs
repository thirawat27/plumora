//! How light the wallpaper is, for letters that stand on it.

use alovira::{Color, Rect};

/// So many parts have a lightness of their own, side by side and one below the other.
const PARTS: (usize, usize) = (64, 36);

#[derive(Clone, Debug, PartialEq)]
pub struct Light(Vec<f32>);

impl Default for Light {
    fn default() -> Self {
        Self(vec![0.0; PARTS.0 * PARTS.1])
    }
}

impl Light {
    /// The same everywhere.
    pub fn of_color(color: Color) -> Self {
        Self(vec![lightness([color.r, color.g, color.b]); PARTS.0 * PARTS.1])
    }

    /// Of red, green, blue and opacity, row by row.
    pub fn of(pixels: &[u8], (width, height): (u32, u32)) -> Self {
        let (width, height) = (width as usize, height as usize);
        // Every fourth dot is enough, and each part has one, however small the picture is.
        let dots = |part: usize, count: usize, long: usize| {
            let from = part * long / count;
            (from..((part + 1) * long / count).max(from + 1)).step_by(4)
        };
        let of_part = |part: usize| {
            let (mut sum, mut count) = (0.0, 0.0);
            for y in dots(part / PARTS.0, PARTS.1, height) {
                for x in dots(part % PARTS.0, PARTS.0, width) {
                    let start = 4 * (y * width + x);
                    let dot = pixels.get(start..).and_then(|it| it.first_chunk::<3>());
                    sum += dot.map_or(0.0, |dot| lightness(dot.map(|part| f32::from(part) / 255.0)));
                    count += 1.0;
                }
            }
            sum / count
        };
        Self((0..PARTS.0 * PARTS.1).map(of_part).collect())
    }

    /// From 0 for black to 1 for white, below this part of a screen as large as this.
    pub fn under(&self, place: Rect, screen: Rect) -> f32 {
        let part = |at: f32, from: f32, long: f32, count: usize| {
            ((at - from) / long.max(1.0) * count as f32).clamp(0.0, count as f32 - 1.0) as usize
        };
        let across = |x| part(x, screen.min.x, screen.width(), PARTS.0);
        let down = |y| part(y, screen.min.y, screen.height(), PARTS.1);
        let (mut sum, mut count) = (0.0, 0.0);
        for y in down(place.min.y)..=down(place.max.y).max(down(place.min.y)) {
            for x in across(place.min.x)..=across(place.max.x).max(across(place.min.x)) {
                sum += self.0[y * PARTS.0 + x];
                count += 1.0;
            }
        }
        sum / count
    }
}

/// As the eye sees it.
fn lightness([red, green, blue]: [f32; 3]) -> f32 {
    0.299 * red + 0.587 * green + 0.114 * blue
}

#[cfg(test)]
mod tests {
    use alovira::{Color, rect};

    use super::Light;

    #[test]
    fn a_picture_is_light_where_it_is() {
        // White on the left, black on the right.
        let pixels: Vec<u8> = (0..200 * 100).flat_map(|at| [if at % 200 < 100 { 255 } else { 0 }; 4]).collect();
        let (light, screen) = (Light::of(&pixels, (200, 100)), rect(0.0, 0.0, 1000.0, 500.0));
        assert!(light.under(rect(20.0, 20.0, 90.0, 40.0), screen) > 0.99);
        assert!(light.under(rect(700.0, 400.0, 900.0, 900.0), screen) < 0.01);
        let both = light.under(screen, screen);
        assert!((0.45..0.55).contains(&both), "{both}");
    }

    #[test]
    fn small_and_broken_pictures_do_no_harm() {
        let screen = rect(0.0, 0.0, 10.0, 10.0);
        for (pixels, size) in [(vec![], (0, 0)), (vec![9; 4], (1, 1)), (vec![9; 7], (300, 300))] {
            assert!((0.0..=1.0).contains(&Light::of(&pixels, size).under(rect(-50.0, -9.0, 900.0, 5.0), screen)));
        }
        assert_eq!(Light::of_color(Color::WHITE).under(screen, screen).round(), 1.0);
    }
}
