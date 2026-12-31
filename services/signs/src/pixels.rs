//! Pictures that programs send as they are.

use plumora_link::Pixels;
use zbus::Variant;

/// The longest side that is kept. The bar shows a third of it in points, and a screen can have fine dots.
const SIDE: u32 = 64;
/// The longest side that is taken.
const LARGEST: u32 = 4096;

/// The best one of a list of them: the smallest that is large enough. Their bytes begin with the opacity.
pub fn best(list: &Variant<'_>) -> Option<Pixels> {
    let Variant::Array(list) = list else { return None };
    let mut best: Option<((u32, u32), &Variant<'_>)> = None;
    for one in list.iter() {
        let Variant::Structure(one) = one else { return None };
        let [Variant::I32(wide), Variant::I32(high), bytes] = one.fields() else { return None };
        let side = |long: i32| u32::try_from(long).ok().filter(|long| (1..=LARGEST).contains(long));
        let Some(size) = side(*wide).zip(side(*high)) else { continue };
        let (now, before) = (size.0.min(size.1), best.map_or(0, |((wide, high), _)| wide.min(high)));
        if if before < SIDE { now > before } else { (SIDE..before).contains(&now) } {
            best = Some((size, bytes));
        }
    }
    let (size, bytes) = best?;
    let bytes: Vec<u8> = bytes.try_clone().ok()?.try_into().ok()?;
    if bytes.len() != size.0 as usize * size.1 as usize * 4 || bytes.as_chunks::<4>().0.iter().all(|it| it[0] == 0) {
        return None;
    }
    let turned = bytes.as_chunks::<4>().0.iter().flat_map(|&[clear, red, green, blue]| [red, green, blue, clear]);
    Some(Pixels { size, bytes: turned.collect() }.within(SIDE))
}

#[cfg(test)]
mod tests {
    use zbus::Variant;

    use super::best;

    fn list(sizes: &[(i32, i32)], clear: u8) -> Variant<'static> {
        let one = |(wide, high): &(i32, i32)| {
            // Of a picture that is too large nobody reads the bytes.
            let count = if *wide > 500 { 0 } else { (wide * high).max(0) as usize };
            (*wide, *high, [clear, 1, 2, 3].repeat(count))
        };
        Variant::new(sizes.iter().map(one).collect::<Vec<_>>())
    }

    #[test]
    fn the_smallest_that_is_large_enough_is_taken() {
        let size = |sizes: &[(i32, i32)]| best(&list(sizes, 255)).map(|pixels| pixels.size);
        assert_eq!(size(&[(16, 16), (64, 64), (22, 22), (256, 256)]), Some((64, 64)));
        assert_eq!(size(&[(16, 16), (22, 22)]), Some((22, 22)));
        assert_eq!(size(&[(-1, 5), (9000, 9000)]), None);
        assert_eq!(size(&[]), None);
        let large = best(&list(&[(256, 128)], 255)).unwrap();
        assert_eq!((large.size, large.bytes.len(), &large.bytes[..4]), ((64, 32), 64 * 32 * 4, &[1, 2, 3, 255][..]));
        // Nothing can be seen of it.
        assert_eq!(best(&list(&[(22, 22)], 0)), None);
    }

    #[test]
    fn a_picture_without_all_its_bytes_is_none() {
        assert_eq!(best(&Variant::new(vec![(22, 22, vec![255_u8; 40])])), None);
        assert_eq!(best(&Variant::new("no picture")), None);
        assert_eq!(best(&Variant::new(vec![1_i32])), None);
    }
}
