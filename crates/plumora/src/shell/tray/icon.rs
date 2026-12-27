//! The pictures of the signs and their menus: found by a name, or sent as they are.

use super::wire::Reader;
use crate::apps;
use crate::shell::parts::{decode_png, read_png};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

/// The longest side that is kept. A sign is a third of it in points, and a screen can have fine dots.
const SIDE: u32 = 64;
/// The longest side that is taken from another program, and the most bytes that such a file may need.
const LARGEST: u32 = 4096;
const MOST: usize = 16 << 20;
/// How many files are looked at in a folder that a program has for its pictures, and how deep it can be.
const FILES: usize = 4000;
const DEPTH: usize = 4;

/// 8 bit RGBA, no larger than it has to be.
#[derive(Debug)]
pub struct Image {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
    /// No two have the same one.
    pub number: u64,
    /// Whether it is only a shape, white or black, so that it cannot be seen on every ground.
    pub is_shape: bool,
}

/// Whether two show the same. Every one that is read has a number of its own.
impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.pixels == other.pixels
    }
}

impl Image {
    fn new(size: (u32, u32), pixels: Vec<u8>) -> Option<Self> {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let is_there = pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0);
        let is_whole = size.0 > 0 && size.1 > 0 && pixels.len() == size.0 as usize * size.1 as usize * 4;
        if !is_there || !is_whole {
            return None;
        }
        let (size, pixels) = smaller(size, pixels);
        let is_shape = is_shape(&pixels);
        Some(Self { size, pixels, number: LAST.fetch_add(1, Ordering::Relaxed), is_shape })
    }

    /// The pixels in another color, if it is only a shape.
    pub fn painted(&self, [red, green, blue]: [u8; 3]) -> Vec<u8> {
        if !self.is_shape {
            return self.pixels.clone();
        }
        self.pixels.as_chunks::<4>().0.iter().flat_map(|pixel| [red, green, blue, pixel[3]]).collect()
    }
}

/// Makes a picture smaller that is larger than needed: every pixel becomes the middle of those that it
/// stands for.
fn smaller((wide, high): (u32, u32), pixels: Vec<u8>) -> ((u32, u32), Vec<u8>) {
    let longest = wide.max(high);
    if longest <= SIDE {
        return ((wide, high), pixels);
    }
    let part = |length: u32| (length * SIDE / longest).max(1);
    let (new_wide, new_high) = (part(wide), part(high));
    let ends = |index: u32, new: u32, old: u32| {
        let start = u64::from(index) * u64::from(old) / u64::from(new);
        let end = (u64::from(index + 1) * u64::from(old)).div_ceil(u64::from(new));
        start as usize..end as usize
    };
    let mut small = Vec::with_capacity(new_wide as usize * new_high as usize * 4);
    for y in 0..new_high {
        for x in 0..new_wide {
            let mut all = [0_u64; 4];
            let mut count = 0;
            for row in ends(y, new_high, high) {
                for column in ends(x, new_wide, wide) {
                    let at = (row * wide as usize + column) * 4;
                    let alpha = u64::from(pixels[at + 3]);
                    for (sum, byte) in all.iter_mut().zip(&pixels[at..at + 3]) {
                        *sum += u64::from(*byte) * alpha;
                    }
                    all[3] += alpha;
                    count += 1;
                }
            }
            // What is not seen has no part in the color.
            small.extend([0, 1, 2].map(|index| (all[index] / all[3].max(1)) as u8));
            small.push((all[3] / count.max(1)) as u8);
        }
    }
    ((new_wide, new_high), small)
}

/// Whether a picture is a sign in one color that is nearly white or nearly black, for a bar that is always
/// dark or always light. One in a gray between them can be seen on both, and may say by it that it is off.
fn is_shape(pixels: &[u8]) -> bool {
    let (mut seen, mut hidden, mut odd) = (0_usize, 0_usize, 0_usize);
    let (mut light, mut least, mut most) = (0_u64, 255, 0);
    for [red, green, blue, alpha] in pixels.as_chunks::<4>().0 {
        if *alpha < 128 {
            hidden += 1;
            continue;
        }
        seen += 1;
        let (low, high) = (*red.min(green).min(blue), *red.max(green).max(blue));
        if high - low > 24 {
            odd += 1;
        }
        light += u64::from(high);
        (least, most) = (least.min(high), most.max(high));
    }
    if seen == 0 || odd * 50 > seen || hidden * 6 < seen || most - least > 90 {
        return false;
    }
    !(90..=170).contains(&(light / seen as u64))
}

/// The best one of a list of pictures, `a(iiay)`: the smallest that is large enough. Their colors come
/// with alpha first.
pub fn best(reader: &mut Reader) -> Option<Image> {
    let mut best: Option<(u32, u32, &[u8])> = None;
    reader.list(8, |reader| {
        let (wide, high, bytes) = (reader.whole()?, reader.whole()?, reader.bytes()?);
        let side = |length: i32| u32::try_from(length).ok().filter(|length| (1..=LARGEST).contains(length));
        if let (Some(wide), Some(high)) = (side(wide), side(high))
            && bytes.len() == wide as usize * high as usize * 4
        {
            let (now, before) = (wide.min(high), best.map_or(0, |(wide, high, _)| wide.min(high)));
            if if before < SIDE { now > before } else { now >= SIDE && now < before } {
                best = Some((wide, high, bytes));
            }
        }
        Some(true)
    });
    let (wide, high, bytes) = best?;
    let pixels = bytes.as_chunks::<4>().0.iter();
    Image::new(
        (wide, high),
        pixels.flat_map(|&[alpha, red, green, blue]| [red, green, blue, alpha]).collect(),
    )
}

/// A picture that was sent as a file.
pub fn from_png(bytes: &[u8]) -> Option<Image> {
    let (wide, high, pixels) = decode_png(std::io::Cursor::new(bytes), MOST).ok()?;
    Image::new((wide, high), pixels)
}

/// The picture with this name, which can also be the path of a file. A program can have a folder of its own
/// with them.
pub fn named(name: &str, folder: &str) -> Option<Image> {
    if name.is_empty() || name.len() > 1000 || name.contains(char::is_control) {
        return None;
    }
    let path = name.strip_prefix("file://").unwrap_or(name);
    if path.starts_with('/') {
        return is_picture(Path::new(path)).then(|| draw(Path::new(path)))?;
    }
    if name.contains('/') {
        return None;
    }
    if folder.starts_with('/')
        && let Some(file) = in_folder(Path::new(folder), name)
    {
        return draw(&file);
    }
    // Themes have many pictures for less exact names: `mail-unread-new` is at least `mail-unread`.
    let plain = name.strip_suffix("-symbolic").unwrap_or(name);
    let shorter = plain.char_indices().rev().filter(|(_, c)| *c == '-').map(|(at, _)| &plain[..at]);
    let names = [name, plain].into_iter().chain(shorter.take(4));
    names.filter(|name| !name.is_empty()).find_map(in_themes).and_then(|file| of_system(&file))
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "svg" || end == "png") && path.is_file()
}

fn in_folder(folder: &Path, name: &str) -> Option<PathBuf> {
    let direct = ["svg", "png"].map(|end| folder.join(format!("{name}.{end}")));
    if let Some(file) = direct.into_iter().find(|file| is_picture(file)) {
        return Some(file);
    }
    let (mut left, mut found) = (FILES, Vec::new());
    walk(folder, name, DEPTH, &mut left, &mut found);
    // A drawing is good in every size, and the longest file is the largest picture.
    found.into_iter().max_by_key(|file| {
        let is_drawing = file.extension().is_some_and(|end| end == "svg");
        (is_drawing, file.metadata().map_or(0, |file| file.len()))
    })
}

fn walk(folder: &Path, name: &str, depth: usize, left: &mut usize, found: &mut Vec<PathBuf>) {
    for file in folder.read_dir().into_iter().flatten().flatten() {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let path = file.path();
        if file.file_type().is_ok_and(|kind| kind.is_dir()) {
            if depth > 0 {
                walk(&path, name, depth - 1, left, found);
            }
        } else if path.file_stem().is_some_and(|stem| stem == name) && is_picture(&path) {
            found.push(path);
        }
    }
}

fn in_themes(name: &str) -> Option<PathBuf> {
    const THEMES: [&str; 5] = ["Plumora", "hicolor", "Papirus", "Adwaita", "breeze"];
    const SIZES: [&str; 11] = [
        "scalable", "symbolic", "64x64", "48x48", "32x32", "24x24", "22x22", "128x128", "256x256", "16x16",
        "22",
    ];
    const KINDS: [&str; 6] = ["status", "panel", "apps", "devices", "actions", "categories"];
    let home = std::env::var("HOME").unwrap_or_default();
    let folders = [
        format!("{home}/.local/share/icons"),
        "/usr/local/share/icons".to_string(),
        "/usr/share/icons".to_string(),
        "/var/lib/flatpak/exports/share/icons".to_string(),
        format!("{home}/.local/share/flatpak/exports/share/icons"),
    ];
    for theme in THEMES {
        for folder in folders.iter().map(|folder| Path::new(folder).join(theme)).filter(|it| it.is_dir()) {
            for size in SIZES {
                for kind in KINDS {
                    // One of these themes has the kinds first.
                    let (first, second) = if theme == "breeze" { (kind, size) } else { (size, kind) };
                    let place = folder.join(first).join(second);
                    for end in ["svg", "png"] {
                        let file = place.join(format!("{name}.{end}"));
                        if file.is_file() {
                            return Some(file);
                        }
                    }
                }
            }
        }
    }
    let others = ["svg", "png"].map(|end| Path::new("/usr/share/pixmaps").join(format!("{name}.{end}")));
    others.into_iter().find(|file| file.is_file())
}

/// A drawing of the system does not change, so that it is kept as a picture.
pub fn of_system(file: &Path) -> Option<Image> {
    let (wide, high, pixels) = read_png(&apps::as_png(file)?).ok()?;
    Image::new((wide, high), pixels)
}

/// The file of a program. Some write another one for every number that they show, so nothing is kept of it.
fn draw(file: &Path) -> Option<Image> {
    if file.metadata().ok()?.len() > MOST as u64 {
        return None;
    }
    if file.extension().is_some_and(|end| end == "png") {
        return from_png(&std::fs::read(file).ok()?);
    }
    let side = SIDE.to_string();
    let drawn = Command::new("timeout")
        .args(["3", "rsvg-convert", "--width", &side, "--height", &side, "--keep-aspect-ratio"])
        .arg(file)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    from_png(&drawn.ok().filter(|drawn| drawn.status.success())?.stdout)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::shell::tray::wire::read;

    pub fn picture(size: (u32, u32), pixel: impl Fn(u32, u32) -> [u8; 4]) -> Option<Image> {
        let all = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        Image::new(size, all.flat_map(|(x, y)| pixel(x, y)).collect())
    }

    fn best_of(list: &[(i32, i32, Vec<u8>)]) -> Option<Image> {
        let message = zbus::Message::method_call("/", "A").unwrap().build(&(list,)).unwrap();
        read(&message, "a(iiay)", best)
    }

    #[test]
    fn a_large_picture_becomes_small() {
        let image =
            picture((400, 200), |x, _| if x < 200 { [255, 0, 0, 255] } else { [9, 9, 9, 0] }).unwrap();
        assert_eq!((image.size, image.pixels.len()), ((64, 32), 64 * 32 * 4));
        assert_eq!((&image.pixels[..4], image.pixels[63 * 4 + 3]), (&[255, 0, 0, 255][..], 0));
        // One that is thin does not go away.
        assert_eq!(picture((4096, 1), |_, _| [1, 2, 3, 255]).unwrap().size, (64, 1));
        assert_eq!(picture((20, 10), |_, _| [1, 2, 3, 255]).unwrap().size, (20, 10));
        assert!(picture((20, 10), |_, _| [1, 2, 3, 0]).is_none());
    }

    #[test]
    fn the_smallest_that_is_large_enough_is_taken() {
        let one = |side: i32| (side, side, [255, 1, 2, 3].repeat((side * side) as usize));
        let size = |list: &[i32]| best_of(&list.iter().map(|side| one(*side)).collect::<Vec<_>>());
        assert_eq!(size(&[16, 24, 48]).unwrap().size, (48, 48));
        let image = size(&[256, 64, 128, 16]).unwrap();
        assert_eq!((image.size, &image.pixels[..4]), ((64, 64), &[1, 2, 3, 255][..]));
        // What says something else than it has is left out.
        let odd =
            [(16, 16, vec![255; 4]), (-1, 5, vec![255; 20]), (0, 0, vec![]), (i32::MAX, i32::MAX, vec![1])];
        assert!(best_of(&odd).is_none());
        assert_eq!(best_of(&[odd.to_vec(), vec![one(8)]].concat()).unwrap().size, (8, 8));
        assert!(best_of(&[]).is_none());
    }

    #[test]
    fn white_and_black_shapes_take_the_color_of_the_bar() {
        let sign = |color: [u8; 3]| {
            picture((20, 20), move |x, _| [color[0], color[1], color[2], if x < 8 { 255 } else { 0 }])
                .unwrap()
        };
        let white = sign([250, 250, 250]);
        assert!(white.is_shape && sign([20, 20, 24]).is_shape);
        assert_eq!(&white.painted([1, 2, 3])[..4], &[1, 2, 3, 255]);
        // A gray one says that it is off, and colors belong to the program.
        assert!(!sign([130, 130, 130]).is_shape && !sign([250, 80, 80]).is_shape);
        // A white sheet with writing on it, or without an edge.
        let sheet = |x: u32, alpha| if x < 4 { [0, 0, 0, 255] } else { [255, 255, 255, alpha] };
        assert!(!picture((20, 20), |x, _| sheet(x, if x < 9 { 255 } else { 0 })).unwrap().is_shape);
        assert!(!picture((20, 20), |_, _| [255; 4]).unwrap().is_shape);
    }

    #[test]
    fn a_program_can_have_a_folder_for_its_pictures() {
        let folder = std::env::temp_dir().join(format!("plumora-tray-{}", std::process::id()));
        let inner = folder.join("hicolor/22x22/apps");
        std::fs::create_dir_all(&inner).unwrap();
        let mut file = Vec::new();
        let mut writer = png::Encoder::new(&mut file, 1, 1);
        writer.set_color(png::ColorType::Rgba);
        writer.write_header().unwrap().write_image_data(&[200, 10, 10, 255]).unwrap();
        std::fs::write(inner.join("mine.png"), &file).unwrap();
        std::fs::write(folder.join("broken.png"), "x").unwrap();
        let place = folder.to_str().unwrap();
        assert_eq!(named("mine", place).unwrap().pixels, [200, 10, 10, 255]);
        assert_eq!(named(inner.join("mine.png").to_str().unwrap(), "").unwrap().size, (1, 1));
        for name in ["broken", "", "../hicolor/22x22/apps/mine", "/etc/passwd", "a\nb"] {
            assert!(named(name, place).is_none(), "{name}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
