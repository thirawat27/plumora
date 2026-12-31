//! Pictures that programs send as they are.

use plumora_link::Pixels;
use zbus::Variant;

/// The longest side that is kept: a popup shows half of it in points, and a screen can have fine dots.
const SIDE: u32 = 96;
/// The longest side that is taken.
const LARGEST: u32 = 4096;

/// From the width, the height, how many bytes a row has, whether it has opacity, how many bits a color has, how many
/// parts a pixel has, and the bytes.
pub fn read(picture: &Variant<'_>) -> Option<Pixels> {
    let Variant::Structure(parts) = picture else { return None };
    let [
        Variant::I32(wide),
        Variant::I32(high),
        Variant::I32(row),
        Variant::Bool(has_clear),
        Variant::I32(8),
        Variant::I32(channels),
        bytes,
    ] = parts.fields()
    else {
        return None;
    };
    let side = |long: i32| u32::try_from(long).ok().filter(|long| (1..=LARGEST).contains(long));
    let (size, row) = (side(*wide).zip(side(*high))?, usize::try_from(*row).ok()?);
    let part = if *has_clear { 4 } else { 3 };
    // A row can be longer than its pixels, and the last one often is not.
    let long = size.0 as usize * part;
    if usize::try_from(*channels).ok()? != part || row < long {
        return None;
    }
    let bytes: Vec<u8> = bytes.try_clone().ok()?.try_into().ok()?;
    if bytes.len() < row.checked_mul(size.1 as usize - 1)?.checked_add(long)? {
        return None;
    }
    let rows = bytes.chunks(row).take(size.1 as usize).flat_map(|row| row[..long].chunks(part));
    let all = rows.flat_map(|pixel| [pixel[0], pixel[1], pixel[2], pixel.get(3).copied().unwrap_or(255)]).collect();
    Some(Pixels { size, bytes: all }.within(SIDE))
}

#[cfg(test)]
mod tests {
    use zbus::Variant;

    use super::read;

    type Parts = (i32, i32, i32, bool, i32, i32, Vec<u8>);

    fn size(parts: Parts) -> Option<(u32, u32)> {
        read(&Variant::new(parts)).map(|pixels| pixels.size)
    }

    #[test]
    fn a_picture_with_and_without_opacity_is_read() {
        // Two rows of two pixels, with two bytes more behind the first row.
        let rgb = vec![1_u8, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12];
        let pixels = read(&Variant::new((2, 2, 8, false, 8, 3, rgb))).unwrap();
        assert_eq!(pixels.bytes, [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]);
        assert_eq!(size((200, 100, 800, true, 8, 4, vec![9; 80_000])), Some((96, 48)));
    }

    #[test]
    fn nonsense_is_no_picture() {
        for wrong in [
            (2, 2, 8, true, 8, 4, vec![0; 15]),
            (2, 2, 4, true, 8, 4, vec![0; 16]),
            (2, 2, 8, true, 8, 3, vec![0; 16]),
            (2, 2, 8, true, 16, 4, vec![0; 16]),
            (-2, 2, 8, true, 8, 4, vec![0; 16]),
            (2, 0, 8, true, 8, 4, Vec::new()),
            (9000, 9000, 36_000, true, 8, 4, Vec::new()),
            (4096, 4096, i32::MAX, true, 8, 4, vec![0; 16]),
        ] {
            assert_eq!(size(wrong.clone()), None, "{wrong:?}");
        }
        assert_eq!(read(&Variant::new("a picture")), None);
    }
}
