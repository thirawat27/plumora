//! The words of PipeWire about what a stream carries, as `spa/pod` lays them out: each has its size, its kind, and itself up
//! to a multiple of eight bytes.

use wayland_client::protocol::wl_shm::Format;

const INT: u32 = 4;
const ID: u32 = 3;
const RECTANGLE: u32 = 10;
const FRACTION: u32 = 11;
const OBJECT: u32 = 15;
const CHOICE: u32 = 19;

const FORMAT: u32 = 0x40003;
const BUFFERS: u32 = 0x40004;
const META: u32 = 0x40005;

/// What a parameter is about.
pub(super) const ALL_FORMATS: u32 = 3;
pub(super) const THE_FORMAT: u32 = 4;
const ALL_BUFFERS: u32 = 5;
const ALL_META: u32 = 6;

const MEDIA: u32 = 1;
const KIND: u32 = 2;
const PIXELS: u32 = 0x20001;
const SIZE: u32 = 0x20003;
const RATE: u32 = 0x20004;
const FASTEST: u32 = 0x20005;

/// A file in the memory, as one bit of those that are possible.
const MEMORY: u32 = 1 << 2;
pub(super) const HEADER: u32 = 1;
pub(super) const HEADER_SIZE: u32 = 32;

/// One object, as words of four bytes. They lie at a multiple of eight.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pod(Vec<u64>);

impl Pod {
    fn new(kind: u32, about: u32, all: &[(u32, Value)]) -> Self {
        let mut body = vec![kind, about];
        for (key, value) in all {
            body.extend([*key, 0]);
            value.write(&mut body);
        }
        let mut words = vec![4 * body.len() as u32, OBJECT];
        words.append(&mut body);
        Self(words.as_chunks::<2>().0.iter().map(|two| join(*two)).collect())
    }

    pub(super) fn place(&self) -> *const u64 {
        self.0.as_ptr()
    }
}

fn join([first, second]: [u32; 2]) -> u64 {
    let (first, second) = (first.to_ne_bytes(), second.to_ne_bytes());
    let mut all = [0; 8];
    all[..4].copy_from_slice(&first);
    all[4..].copy_from_slice(&second);
    u64::from_ne_bytes(all)
}

enum Value {
    Id(u32),
    Int(u32),
    Two(u32, [u32; 2]),
    /// The usual one, the least and the most.
    Range(u32, [[u32; 2]; 3]),
    IntRange([u32; 3]),
    /// Any of these bits.
    Flags(u32),
}

impl Value {
    /// Always a multiple of eight bytes.
    fn write(&self, to: &mut Vec<u32>) {
        match self {
            Self::Id(id) => to.extend([4, ID, *id, 0]),
            Self::Int(number) => to.extend([4, INT, *number, 0]),
            Self::Two(kind, [one, other]) => to.extend([8, *kind, *one, *other]),
            Self::Range(kind, all) => {
                to.extend([16 + 24, CHOICE, 1, 0, 8, *kind]);
                to.extend(all.iter().flatten());
            }
            Self::IntRange([usual, least, most]) => {
                to.extend([16 + 12, CHOICE, 1, 0, 4, INT, *usual, *least, *most, 0]);
            }
            Self::Flags(bits) => to.extend([16 + 4, CHOICE, 4, 0, 4, INT, *bits, 0]),
        }
    }
}

/// How PipeWire calls these pixels, of which Wayland names the bytes from the last to the first.
fn pixels(format: Format) -> Option<u32> {
    Some(match format {
        Format::Xbgr8888 => 7,
        Format::Xrgb8888 => 8,
        Format::Abgr8888 => 11,
        Format::Argb8888 => 12,
        _ => return None,
    })
}

/// Pictures that come when something changes, and never more than so many in a second.
pub(super) fn offer(size: (u32, u32), format: Format, most: u32) -> Option<Pod> {
    let rates = Value::Range(FRACTION, [[most, 1], [1, 1], [most, 1]]);
    let all = [
        (MEDIA, Value::Id(2)),
        (KIND, Value::Id(1)),
        (PIXELS, Value::Id(pixels(format)?)),
        (SIZE, Value::Two(RECTANGLE, [size.0, size.1])),
        (RATE, Value::Two(FRACTION, [0, 1])),
        (FASTEST, rates),
    ];
    Some(Pod::new(FORMAT, ALL_FORMATS, &all))
}

/// How many pictures there may be at a time, and where their pixels are.
pub(super) fn buffers(size: (u32, u32)) -> Pod {
    let row = size.0 * 4;
    let all = [
        (1, Value::IntRange([4, 2, 8])),
        (2, Value::Int(1)),
        (3, Value::Int(row * size.1)),
        (4, Value::Int(row)),
        (6, Value::Flags(MEMORY)),
    ];
    Pod::new(BUFFERS, ALL_BUFFERS, &all)
}

/// Each picture says when it was taken.
pub(super) fn header() -> Pod {
    Pod::new(META, ALL_META, &[(1, Value::Id(HEADER)), (2, Value::Int(HEADER_SIZE))])
}

/// Whether memory of a file is possible, where PipeWire says what is.
pub(super) fn takes_memory(kinds: u32) -> bool {
    kinds & MEMORY != 0
}

/// The size of the pictures, and how many of them somebody wants in a second. `all` is an object without its first eight
/// bytes.
pub(super) fn agreed(all: &[u32]) -> Option<((u32, u32), Option<u32>)> {
    if *all.first()? != FORMAT {
        return None;
    }
    let (mut size, mut rate) = (None, None);
    let mut rest = all.get(2..)?;
    while let [key, _, bytes, kind, value @ ..] = rest {
        let long = bytes.div_ceil(8) as usize * 2;
        // A choice with one value is as good as the value.
        let value = value.get(..long)?;
        let (kind, inner) = if *kind == CHOICE { (value.get(3)?, value.get(4..)?) } else { (kind, value) };
        match (*key, *kind, inner) {
            (SIZE, RECTANGLE, [wide, high, ..]) => size = Some((*wide, *high)),
            (FASTEST, FRACTION, [times, seconds, ..]) if *times > 0 && *seconds > 0 => {
                rate = Some((times / seconds).max(1));
            }
            _ => {}
        }
        rest = &rest[4 + long..];
    }
    Some((size?, rate))
}

#[cfg(test)]
mod tests {
    use wayland_client::protocol::wl_shm::Format;

    use super::{Pod, Value, agreed, buffers, header, offer, takes_memory};

    fn words(pod: &Pod) -> Vec<u32> {
        let parts = pod.0.iter().map(|two| two.to_ne_bytes());
        let parts = parts.flat_map(|all| [[all[0], all[1], all[2], all[3]], [all[4], all[5], all[6], all[7]]]);
        parts.map(u32::from_ne_bytes).collect()
    }

    #[test]
    fn what_is_offered_can_be_read_again() {
        let pod = words(&offer((1366, 768), Format::Xrgb8888, 60).unwrap());
        assert_eq!((pod[0] as usize, pod[1]), (4 * (pod.len() - 2), 15));
        assert_eq!(agreed(&pod[2..]), Some(((1366, 768), Some(60))));
        assert_eq!(offer((1, 1), Format::Rgb565, 60), None);
    }

    #[test]
    fn what_is_no_format_or_is_cut_off_is_not_read() {
        assert_eq!(agreed(&words(&header())[2..]), None);
        let pod = words(&offer((4, 4), Format::Xrgb8888, 60).unwrap());
        for end in 2..pod.len() - 1 {
            agreed(&pod[2..end]);
        }
        assert_eq!(agreed(&[]), None);
    }

    #[test]
    fn every_part_ends_at_eight_bytes() {
        for value in [Value::IntRange([1, 2, 3]), Value::Flags(4), Value::Id(1), Value::Two(10, [1, 2])] {
            let mut all = Vec::new();
            value.write(&mut all);
            assert_eq!(all.len() % 2, 0);
            assert_eq!(all.len(), 2 + all[0].div_ceil(8) as usize * 2);
        }
        assert_eq!(words(&buffers((10, 10))).len() % 2, 0);
        assert!(takes_memory(0b110) && !takes_memory(0b1000));
    }
}
