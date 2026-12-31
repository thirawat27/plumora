//! Icons that somebody pulls away: to another place of the desktop, or into another program.

use std::ffi::OsString;
use std::path::PathBuf;

use alovira::{Vec2, vec2};
use plumora_look::surface::{Carried, CarriedPicture};
use plumora_look::{Icon, icon_pixels};

use super::tile::ICON;

/// More of them are not seen while they go.
const MOST_SEEN: usize = 4;
/// So far each one looks out behind the one before it.
const STEP: f32 = 9.0;

#[derive(Clone, Debug)]
pub struct Carry {
    pub names: Vec<OsString>,
    /// Where they were taken.
    pub from: Vec2,
    /// Where they are, as long as that is on the desktop.
    pub over: Option<Vec2>,
    /// Somebody has let go, and perhaps still says where.
    pub has_ended: bool,
}

/// `held` is the point of the first icon by which it is held.
pub fn carried(files: Vec<PathBuf>, icons: &[Icon], held: Vec2, scale: f32) -> Carried {
    let count = icons.len().clamp(1, MOST_SEEN);
    let points = (ICON + STEP * (count - 1) as f32).ceil();
    let pixels = |points: f32| (points * scale).round().max(1.0) as u32;
    let (whole, one) = (pixels(points), pixels(ICON));
    let mut all = vec![0; whole as usize * whole as usize * 4];
    for (number, icon) in icons.iter().enumerate().take(count).rev() {
        let away = pixels(STEP * number as f32 + 0.01).min(whole - one);
        if let Some(icon) = icon_pixels(icon, one) {
            lay(&mut all, whole, &icon, one, if number == 0 { 0 } else { away });
        }
    }
    let held = vec2(held.x.clamp(0.0, ICON), held.y.clamp(0.0, ICON));
    let picture = CarriedPicture {
        size: (whole, whole),
        points: (points as u32, points as u32),
        pixels: all,
        held: (held.x.round() as i32, held.y.round() as i32),
    };
    Carried { files, picture }
}

/// Lays a square over a larger one, so far away from its corner.
fn lay(all: &mut [u8], whole: u32, one: &[u8], size: u32, away: u32) {
    for (at, above) in one.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (at as u32 % size + away, at as u32 / size + away);
        let start = (y * whole + x) as usize * 4;
        let Some(below) = all.get_mut(start..start + 4).filter(|_| x < whole) else { continue };
        let (over, under) = (f32::from(above[3]) / 255.0, f32::from(below[3]) / 255.0);
        let sum = over + under * (1.0 - over);
        if sum > 0.0 {
            for (color, above) in below.iter_mut().zip(above).take(3) {
                let mixed = f32::from(*above) * over + f32::from(*color) * under * (1.0 - over);
                *color = (mixed / sum).round() as u8;
            }
            below[3] = (sum * 255.0).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use alovira::vec2;
    use plumora_look::Icon;
    use plumora_look::files::FOLDER;

    use super::{carried, lay};

    #[test]
    fn icons_lie_over_each_other() {
        let mut all = [0, 0, 255, 255].repeat(4);
        lay(&mut all, 2, &[255, 0, 0, 128], 1, 1);
        assert_eq!(all[..12], [0, 0, 255, 255].repeat(3));
        assert_eq!(all[12..], [128, 0, 127, 255]);
        let mut clear = vec![0; 4];
        lay(&mut clear, 1, &[9, 8, 7, 100], 1, 0);
        assert_eq!(clear, [9, 8, 7, 100]);
    }

    #[test]
    fn a_picture_shows_some_of_them() {
        for (count, points) in [(0, 48), (1, 48), (3, 66), (90, 75)] {
            let icons = vec![Icon::Drawing(FOLDER); count];
            let carried = carried(vec!["/a".into()], &icons, vec2(-5.0, 900.0), 1.5);
            let size = (points as f32 * 1.5f32).round() as u32;
            assert_eq!((carried.picture.points, carried.picture.size), ((points, points), (size, size)));
            assert_eq!(carried.picture.pixels.len(), (size * size * 4) as usize);
            assert_eq!((carried.picture.held, carried.picture.pixels.iter().any(|it| *it > 0)), ((0, 48), count > 0));
        }
    }
}
