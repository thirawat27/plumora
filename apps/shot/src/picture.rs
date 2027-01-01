//! The pixels of a picture: a part of it, what is made illegible, and what somebody has drawn over it.

use std::hash::{BuildHasher, Hasher, RandomState};

use plumora_base::Area;
use plumora_look::Image;

/// Row by row: red, green, blue and opacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
}

/// A part that nobody can read any more. Its squares have the colors that were there, but at other places: from squares
/// that stay where they were, somebody who knows the font can find out the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hidden {
    pub area: Area,
    /// How long the sides of a square are. The last ones may be cut.
    pub square: i32,
    pub colors: Vec<[u8; 3]>,
}

/// How many of this length there are, with the last one that may be cut.
fn parts(all: i32, one: i32) -> i32 {
    (all + one - 1) / one.max(1)
}

impl Hidden {
    /// How many squares lie beside each other.
    pub fn columns(&self) -> i32 {
        parts(self.area.width, self.square)
    }

    /// Each square with its color.
    pub fn squares(&self) -> impl Iterator<Item = (Area, [u8; 3])> + '_ {
        let Area { x, y, width, height } = self.area;
        self.colors.iter().zip(0..).map(move |(color, number)| {
            let (left, up) = (number % self.columns() * self.square, number / self.columns() * self.square);
            let (wide, high) = (self.square.min(width - left), self.square.min(height - up));
            (Area::new(x + left, y + up, wide, high), *color)
        })
    }
}

/// Not more in a row, so that they are drawn quickly and nothing small is left.
const SQUARES: i32 = 40;

impl Picture {
    pub fn all(&self) -> Area {
        Area::new(0, 0, self.size.0.cast_signed(), self.size.1.cast_signed())
    }

    /// The color of a point inside of it.
    pub fn color(&self, x: i32, y: i32) -> [u8; 3] {
        let at = (y as usize * self.size.0 as usize + x as usize) * 4;
        self.pixels.get(at..at + 3).map_or([0; 3], |color| [color[0], color[1], color[2]])
    }

    /// A part that lies inside of it.
    pub fn cut(&self, area: Area) -> Self {
        let (wide, long) = (self.size.0 as usize * 4, area.width as usize * 4);
        let rows = self.pixels.chunks_exact(wide).skip(area.y as usize).take(area.height as usize);
        let pixels = rows.flat_map(|row| &row[area.x as usize * 4..][..long]).copied().collect();
        Self { size: (area.width as u32, area.height as u32), pixels }
    }

    /// `least` is how large the squares have to be.
    pub fn hidden(&self, area: Area, least: i32) -> Hidden {
        let square = least.max(parts(area.width.max(area.height), SQUARES)).max(1);
        let mut hidden = Hidden { area, square, colors: Vec::new() };
        let rows = parts(area.height, square);
        hidden.colors = vec![[0; 3]; (hidden.columns() * rows) as usize];
        hidden.colors = hidden.squares().map(|(square, _)| self.usual_color(square)).collect();
        // Each run of it gives other numbers.
        let chance = RandomState::new();
        for last in (1..hidden.colors.len()).rev() {
            let mut one = chance.build_hasher();
            one.write_usize(last);
            hidden.colors.swap(last, (one.finish() % (last as u64 + 1)) as usize);
        }
        hidden
    }

    /// The middle of all colors there.
    fn usual_color(&self, area: Area) -> [u8; 3] {
        let mut sum = [0_u64; 3];
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                let color = self.color(x, y);
                (0..3).for_each(|part| sum[part] += u64::from(color[part]));
            }
        }
        let count = (area.width as u64 * area.height as u64).max(1);
        sum.map(|sum| (sum / count) as u8)
    }

    /// Nothing of what was there is left. `area` is the part of the first picture that this one shows.
    pub fn hide(&mut self, hidden: &Hidden, area: Area) {
        for (square, [red, green, blue]) in hidden.squares() {
            let (left, right) = (square.x.max(area.x), (square.x + square.width).min(area.x + area.width));
            let (top, bottom) = (square.y.max(area.y), (square.y + square.height).min(area.y + area.height));
            for y in top..bottom {
                for x in left..right {
                    let at = ((y - area.y) as usize * self.size.0 as usize + (x - area.x) as usize) * 4;
                    self.pixels[at..at + 4].copy_from_slice(&[red, green, blue, u8::MAX]);
                }
            }
        }
    }

    /// Something of the same size lies over it now.
    pub fn cover(&mut self, over: &Image) {
        let (own, _) = self.pixels.as_chunks_mut::<4>();
        for (own, over) in own.iter_mut().zip(over.pixels.as_chunks::<4>().0) {
            let left = u32::from(u8::MAX - over[3]);
            if left == u32::from(u8::MAX) {
                continue;
            }
            let opacity = u32::from(own[3]);
            let all = (u32::from(over[3]) * 255 + opacity * left).max(1);
            // The colors of the other one are blue first, and multiplied already.
            for (part, over) in [over[2], over[1], over[0]].into_iter().enumerate() {
                let sum = u32::from(over) * 255 * 255 + u32::from(own[part]) * opacity * left;
                own[part] = ((sum + all / 2) / all).min(255) as u8;
            }
            own[3] = ((all + 127) / 255).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use plumora_base::Area;
    use plumora_look::Image;

    use super::Picture;

    /// Each pixel has another color.
    fn picture(wide: u32, high: u32) -> Picture {
        let pixel = |number: u32| [(number % 251) as u8, (number / 251) as u8, 7, 255];
        Picture { size: (wide, high), pixels: (0..wide * high).flat_map(pixel).collect() }
    }

    #[test]
    fn a_part_has_the_same_pixels() {
        let whole = picture(20, 10);
        let part = whole.cut(Area::new(3, 2, 5, 4));
        assert_eq!((part.size, part.pixels.len()), ((5, 4), 80));
        assert_eq!((part.color(0, 0), part.color(4, 3)), (whole.color(3, 2), whole.color(7, 5)));
        assert_eq!(whole.cut(whole.all()), whole);
    }

    #[test]
    fn what_is_hidden_leaves_no_pixel_as_it_was() {
        let mut whole = picture(100, 60);
        let before = whole.clone();
        let area = Area::new(10, 10, 50, 25);
        let hidden = whole.hidden(area, 8);
        assert_eq!((hidden.columns(), hidden.colors.len()), (7, 28));
        whole.hide(&hidden, whole.all());
        for (square, color) in hidden.squares() {
            assert_eq!(whole.color(square.x, square.y), color);
            assert_eq!(whole.color(square.x + square.width - 1, square.y + square.height - 1), color);
        }
        assert_eq!(whole.color(9, 10), before.color(9, 10));
        assert_eq!(whole.color(60, 34), before.color(60, 34));
        // The squares do not lie where they were.
        let real: Vec<_> = hidden.squares().map(|(square, _)| before.usual_color(square)).collect();
        assert_ne!(real, hidden.colors);
        let sorted = |mut colors: Vec<[u8; 3]>| {
            colors.sort_unstable();
            colors
        };
        assert_eq!(sorted(real), sorted(hidden.colors.clone()));
        // In a part of the picture it lies at the same place.
        let part = Area::new(30, 5, 20, 50);
        let mut cut = before.cut(part);
        cut.hide(&hidden, part);
        assert_eq!(cut, whole.cut(part));
    }

    #[test]
    fn a_large_part_has_large_squares() {
        let whole = picture(400, 20);
        assert_eq!(whole.hidden(whole.all(), 4).square, 10);
    }

    #[test]
    fn what_was_drawn_lies_over_it() {
        let mut own = Picture { size: (4, 1), pixels: [[100, 100, 100, 255]; 4].concat() };
        own.pixels[12..].copy_from_slice(&[9, 9, 9, 0]);
        // Nothing, red, half blue, and half blue on nothing.
        let over = [[0, 0, 0, 0], [0, 0, 255, 255], [128, 0, 0, 128], [128, 0, 0, 128]].concat();
        own.cover(&Image { pixels: over, size: (4, 1) });
        let color = |at: i32| own.color(at, 0);
        assert_eq!([color(0), color(1)], [[100; 3], [255, 0, 0]]);
        assert!(color(2)[2].abs_diff(178) < 2 && color(2)[0].abs_diff(50) < 2, "{:?}", color(2));
        assert_eq!((color(3), own.pixels[15]), ([0, 0, 255], 128));
    }
}
