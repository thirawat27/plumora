//! The pictures that messages bring. Whatever comes, only a small copy of it stays.

use super::wire::Raw;
use crate::shell::decode_png;
use crate::style::{Part, Style, frame};
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

/// As many points as the largest place for one has on a screen with small points.
pub const SIDE: u32 = 128;

/// The largest file that is read, and the most that it may need when it is open.
const LARGEST_FILE: u64 = 32 << 20;
const MOST: usize = 64 << 20;
const LONGEST_SIDE: i32 = 20_000;

/// A small square picture: 8 bit RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct Small {
    pub side: u32,
    pub pixels: Vec<u8>,
    /// Another one for each picture, also after the desktop has started again.
    pub number: u64,
}

impl Small {
    pub fn new(side: u32, pixels: Vec<u8>) -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = UNIX_EPOCH.elapsed().map_or(0, |time| time.as_micros() as u64);
        let before = LAST.fetch_max(now, Ordering::Relaxed);
        let number = if now > before { now } else { LAST.fetch_add(1, Ordering::Relaxed) + 1 };
        Self { side, pixels, number }
    }

    pub fn from_raw(raw: &Raw) -> Option<Self> {
        let sides = 1..=LONGEST_SIDE;
        let channels = if raw.alpha { 4 } else { 3 };
        if raw.bits != 8
            || raw.channels != channels
            || !sides.contains(&raw.width)
            || !sides.contains(&raw.height)
        {
            return None;
        }
        let (wide, stride) = (raw.width as usize * channels as usize, usize::try_from(raw.stride).ok()?);
        // The last row often ends without what fills up the others.
        let needed = stride.checked_mul(raw.height as usize - 1)?.checked_add(wide)?;
        if stride < wide || raw.pixels.len() < needed {
            return None;
        }
        Some(Self::shrink((raw.width as u32, raw.height as u32), |x, y| {
            let at = y as usize * stride + x as usize * channels as usize;
            let part = &raw.pixels[at..at + channels as usize];
            [part[0], part[1], part[2], part.get(3).copied().unwrap_or(255)]
        }))
    }

    /// Reads a PNG, or lets another program draw what has another kind. That one is ended when it takes
    /// too long.
    pub fn from_file(path: &Path) -> Option<Self> {
        let mut bytes = Vec::new();
        open(path)?.take(LARGEST_FILE).read_to_end(&mut bytes).ok()?;
        if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            return Self::from_png(bytes);
        }
        let mut program = Command::new("timeout");
        program.args(["5", "rsvg-convert", "--width", "128", "--height", "128"]);
        // A photo stands in a drawing, for the same program.
        let photo = frame(path, (SIDE, SIDE), &Style::default(), Part::default()).ok();
        let output = match photo {
            Some(photo) => convert(program.arg("--unlimited"), photo.as_bytes())?,
            None => convert(program.arg("--keep-aspect-ratio"), &bytes)?,
        };
        Self::from_png(output)
    }

    fn from_png(bytes: Vec<u8>) -> Option<Self> {
        let (width, height, pixels) = decode_png(Cursor::new(bytes), MOST).ok()?;
        if width == 0 || height == 0 {
            return None;
        }
        Some(Self::shrink((width, height), |x, y| {
            let at = (y as usize * width as usize + x as usize) * 4;
            pixels.get(at..at + 4).map_or([0; 4], |part| [part[0], part[1], part[2], part[3]])
        }))
    }

    /// Makes it small and square. A photo loses what is too long; something with holes, such as a logo, is
    /// there as a whole.
    fn shrink((width, height): (u32, u32), pixel: impl Fn(u32, u32) -> [u8; 4]) -> Self {
        let grid = |side: u32| (0..16).map(move |step| (side - 1) * step / 15);
        let is_solid = grid(height).all(|y| grid(width).all(|x| pixel(x, y)[3] > 250));
        // How much of the picture the square shows.
        let part = if is_solid { width.min(height) } else { width.max(height) };
        let side = part.min(SIDE);
        let (left, top) = (
            (i64::from(width) - i64::from(part)) / 2,
            // The faces of people stand above the middle.
            (i64::from(height) - i64::from(part)) / if is_solid { 3 } else { 2 },
        );
        let mut pixels = Vec::with_capacity(side as usize * side as usize * 4);
        // So many points in each direction become one. More would only take longer.
        let samples = part.div_ceil(side).min(4);
        for y in 0..side {
            for x in 0..side {
                let mut sum = [0_u32; 4];
                for (down, right) in (0..samples).flat_map(|a| (0..samples).map(move |b| (a, b))) {
                    let at = |step: u32, sample: u32| {
                        i64::from(step * samples + sample) * i64::from(part) / i64::from(side * samples)
                    };
                    let (from_left, from_top) = (left + at(x, right), top + at(y, down));
                    let is_there = (0..i64::from(width)).contains(&from_left)
                        && (0..i64::from(height)).contains(&from_top);
                    if is_there {
                        let [red, green, blue, alpha] = pixel(from_left as u32, from_top as u32);
                        // What cannot be seen has no color either.
                        let alpha = u32::from(alpha);
                        for (sum, color) in sum.iter_mut().zip([red, green, blue]) {
                            *sum += u32::from(color) * alpha;
                        }
                        sum[3] += alpha;
                    }
                }
                let [red, green, blue, alpha] = sum;
                let color = |sum: u32| sum.checked_div(alpha).unwrap_or(0) as u8;
                pixels.extend([color(red), color(green), color(blue), (alpha / (samples * samples)) as u8]);
            }
        }
        Self::new(side, pixels)
    }
}

/// A real file that is not too large. To open a pipe would wait for its other end.
fn open(path: &Path) -> Option<File> {
    let nonblock = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    let file = OpenOptions::new().read(true).custom_flags(nonblock).open(path).ok()?;
    file.metadata().is_ok_and(|data| data.is_file() && data.len() <= LARGEST_FILE).then_some(file)
}

/// What a program makes of its input, which it may also leave unread.
fn convert(program: &mut Command, input: &[u8]) -> Option<Vec<u8>> {
    let mut program =
        program.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    if let Some(mut to) = program.stdin.take() {
        _ = std::io::Write::write_all(&mut to, input);
    }
    let output = program.wait_with_output().ok()?;
    output.status.success().then_some(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(width: i32, height: i32, alpha: bool, pixels: &[u8]) -> Raw<'_> {
        let channels = if alpha { 4 } else { 3 };
        Raw { width, height, stride: width.wrapping_mul(channels), alpha, bits: 8, channels, pixels }
    }

    #[test]
    fn a_picture_becomes_small() {
        // The left half is red and the right half blue.
        let pixels: Vec<u8> =
            (0..400 * 200).flat_map(|at| if at % 400 < 200 { [255, 0, 0] } else { [0, 0, 255] }).collect();
        let small = Small::from_raw(&raw(400, 200, false, &pixels)).unwrap();
        assert_eq!((small.side, small.pixels.len()), (128, 128 * 128 * 4));
        assert_eq!(small.pixels[..4], [255, 0, 0, 255]);
        assert_eq!(small.pixels[127 * 4..128 * 4], [0, 0, 255, 255]);
        // Something with holes is there as a whole.
        let mut pixels = vec![0; 20 * 10 * 4];
        pixels[..4].copy_from_slice(&[9, 9, 9, 255]);
        let small = Small::from_raw(&raw(20, 10, true, &pixels)).unwrap();
        assert_eq!(small.side, 20);
        assert_eq!(small.pixels[5 * 20 * 4..][..4], [9, 9, 9, 255]);
        assert_eq!(small.pixels[..4], [0; 4]);
    }

    #[test]
    fn a_picture_that_lies_is_none() {
        let bytes = [0; 64];
        assert!(Small::from_raw(&raw(4, 4, true, &bytes)).is_some());
        for broken in [
            raw(4, 5, true, &bytes),
            raw(0, 4, true, &bytes),
            raw(-4, 4, true, &bytes),
            raw(i32::MAX, i32::MAX, false, &bytes),
            Raw { stride: 1, ..raw(4, 4, true, &bytes) },
            Raw { stride: -16, ..raw(4, 4, true, &bytes) },
            Raw { stride: i32::MAX, ..raw(4, 4, true, &bytes) },
            Raw { bits: 16, ..raw(4, 4, true, &bytes) },
            Raw { channels: 3, ..raw(4, 4, true, &bytes) },
        ] {
            assert_eq!(Small::from_raw(&broken), None, "{broken:?}");
        }
    }

    #[test]
    fn only_a_real_file_is_opened() {
        assert!(open(Path::new("/dev/zero")).is_none());
        assert!(open(Path::new("/")).is_none());
        assert!(open(Path::new("/nothing")).is_none());
        let place = std::env::temp_dir().join(format!("undora-pipe-{}", std::process::id()));
        if Command::new("mkfifo").arg(&place).status().is_ok_and(|status| status.success()) {
            assert!(open(&place).is_none());
            std::fs::remove_file(&place).unwrap();
        }
    }
}
