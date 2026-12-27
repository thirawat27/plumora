//! The lock as simple as it can be: a field with dots, drawn without a font and without a graphics card. It is
//! there when everything else has failed, so that the person can still come in.

/// Behind everything until there is a wallpaper: blue, green, red and one that means nothing.
pub(super) const GROUND: [u8; 4] = [0x33, 0x24, 0x1B, 0xFF];

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rough {
    pub letters: usize,
    pub is_busy: bool,
    pub is_bad: bool,
}

pub(super) fn plain((width, height): (u32, u32)) -> Vec<u8> {
    GROUND.repeat(width as usize * height as usize)
}

impl Rough {
    pub(super) fn draw(self, size: (u32, u32), scale: u32) -> Vec<u8> {
        const FIELD: [u8; 4] = [0x4F, 0x3E, 0x33, 0xFF];
        const INK: [u8; 4] = [0xF5, 0xF0, 0xEB, 0xFF];
        const QUIET: [u8; 4] = [0x9A, 0x8C, 0x80, 0xFF];
        const BAD: [u8; 4] = [0x5A, 0x50, 0xE5, 0xFF];
        let mut pixels = plain(size);
        let mut fill = |left: i32, top: i32, width: i32, height: i32, color: [u8; 4]| {
            let (scale, wide, high) = (scale as i32, size.0 as i32, size.1 as i32);
            // The places count from the middle of the screen.
            let across = |place: i32| (wide / 2 + place * scale).clamp(0, wide) as usize;
            let down = |place: i32| (high / 2 + place * scale).clamp(0, high) as usize;
            let (from, to) = (across(left), across(left + width));
            for row in down(top)..down(top + height) {
                let start = row * wide as usize;
                pixels[(start + from) * 4..(start + to) * 4].as_chunks_mut::<4>().0.iter_mut().for_each(
                    |dot| {
                        *dot = color;
                    },
                );
            }
        };
        // A lock.
        fill(-14, -84, 28, 6, INK);
        fill(-14, -84, 6, 26, INK);
        fill(8, -84, 6, 26, INK);
        fill(-22, -60, 44, 32, INK);
        fill(-162, -2, 324, 52, if self.is_bad { BAD } else { QUIET });
        fill(-160, 0, 320, 48, FIELD);
        let count = self.letters.min(20) as i32;
        let color = if self.is_busy { QUIET } else { INK };
        (0..count).for_each(|index| fill(-count * 7 + index * 14 + 3, 20, 8, 8, color));
        if self.is_busy {
            fill(-20, 60, 40, 4, INK);
        }
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_opaque_on_every_screen() {
        for size in [(1, 1), (0, 0), (200, 40), (1366, 768), (1080, 1920)] {
            for scale in [1, 2, 3] {
                let look = Rough { letters: 500, is_busy: true, is_bad: true };
                let pixels = look.draw(size, scale);
                assert_eq!(pixels.len(), size.0 as usize * size.1 as usize * 4);
                assert!(pixels.as_chunks::<4>().0.iter().all(|dot| dot[3] == 255));
            }
        }
    }

    #[test]
    fn every_letter_and_every_mistake_is_seen() {
        let draw = |letters, is_bad| Rough { letters, is_bad, is_busy: false }.draw((640, 480), 1);
        assert_ne!(draw(0, false), draw(1, false));
        assert_ne!(draw(1, false), draw(2, false));
        assert_ne!(draw(0, false), draw(0, true));
        assert_eq!(draw(20, false), draw(500, false));
    }
}
