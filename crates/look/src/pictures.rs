//! Pictures in many colors, such as the icons of programs. They become pixels in the size in which they are shown.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use alovira::{Id, ImageId, Rect, Ui};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

/// A drawing of ours in SVG, and its name, which no other one has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Picture {
    pub name: &'static str,
    pub svg: &'static [u8],
}

/// For a program that has no icon.
pub const PROGRAM: Picture = Picture { name: "program", svg: include_bytes!("../../../assets/icons/program.svg") };

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Icon {
    Drawing(Picture),
    /// A PNG or SVG on the disk. The number is another one when there may be something else in it.
    File(Arc<Path>, u32),
}

/// Draws it as large as there is room, in the middle.
pub fn show_picture(ui: &mut Ui, place: Rect, picture: Picture) {
    show(ui, place, ("picture", picture.name), |size| draw(picture.svg, size));
}

/// The same with an icon. One that cannot be read becomes that of any program.
pub fn show_icon(ui: &mut Ui, place: Rect, icon: &Icon) {
    match icon {
        Icon::Drawing(picture) => show_picture(ui, place, *picture),
        Icon::File(path, age) => {
            let is_there = show(ui, place, ("icon", path, age), |size| {
                let bytes = read(path)?;
                if bytes.starts_with(PNG) { shrink(&bytes, size) } else { draw(&bytes, size) }
            });
            if !is_there {
                show_picture(ui, place, PROGRAM);
            }
        }
    }
}

/// Whether there is something to see.
fn show(ui: &mut Ui, place: Rect, name: impl std::hash::Hash, draw: impl Fn(u32) -> Option<Vec<u8>>) -> bool {
    let pixels = (place.width().min(place.height()) * ui.ctx.pixels_per_point()).round();
    if pixels < 1.0 {
        return true;
    }
    // The pixels stay with the context, once for each size.
    let id = Id::new((name, pixels as u32));
    let image: Option<ImageId> = match ui.ctx.get(id) {
        Some(known) => known,
        None => {
            let image = draw(pixels as u32);
            let image = image.and_then(|rgba| ui.ctx.add_image(pixels as u32, pixels as u32, rgba));
            ui.ctx.set(id, Some(image));
            image
        }
    };
    if let Some(image) = image {
        ui.painter().image(place, 0.0, image);
    }
    image.is_some()
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Nobody has a larger icon.
const LARGEST: u64 = 8 << 20;
const LONGEST: u32 = 4096;

fn read(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(LARGEST + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LARGEST).then_some(bytes)
}

/// The same pixels as `draw` makes, from a PNG.
fn shrink(png: &[u8], size: u32) -> Option<Vec<u8>> {
    // A small file can say that it is huge.
    let long = |at: usize| png.get(at..at + 4)?.try_into().ok().map(u32::from_be_bytes);
    if long(16)?.max(long(20)?) > LONGEST {
        return None;
    }
    let mut picture = Pixmap::decode_png(png).ok()?;
    // Going down in one step would leave most pixels out.
    while picture.width().max(picture.height()) >= 2 * size && picture.width().min(picture.height()) > 1 {
        picture = halved(&picture)?;
    }
    let mut pixels = Pixmap::new(size, size)?;
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let scale = size as f32 / width.max(height);
    let away = |long: f32| (size as f32 - long * scale) / 2.0;
    let place = Transform::from_translate(away(width), away(height)).pre_scale(scale, scale);
    let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..PixmapPaint::default() };
    pixels.draw_pixmap(0, 0, picture.as_ref(), &paint, place, None);
    Some(pixels.take_demultiplied())
}

/// Each pixel is the middle of four.
fn halved(picture: &Pixmap) -> Option<Pixmap> {
    let (width, height, from) = (picture.width() as usize, picture.height() as usize, picture.data());
    let mut half = Pixmap::new((width / 2) as u32, (height / 2) as u32)?;
    let long = width / 2;
    for (at, pixel) in half.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let first = (at / long * 2 * width + at % long * 2) * 4;
        for (part, value) in pixel.iter_mut().enumerate() {
            let four = [0, 4, width * 4, width * 4 + 4].map(|next| u32::from(from[first + next + part]));
            *value = ((four.iter().sum::<u32>() + 2) / 4) as u8;
        }
    }
    Some(half)
}

/// The pixels of a square: red, green, blue and opacity. Nothing when it is no drawing.
fn draw(svg: &[u8], size: u32) -> Option<Vec<u8>> {
    let tree = Tree::from_data(svg, &Options::default(), &Resolvers::default()).ok()?;
    let mut pixels = Pixmap::new(size, size)?;
    let own = tree.size();
    let scale = size as f32 / own.width().max(own.height());
    let away = |long: f32| (size as f32 - long * scale) / 2.0;
    let place = Transform::from_translate(away(own.width()), away(own.height())).pre_scale(scale, scale);
    resvg::render(&tree, place, &mut pixels.as_mut());
    // Some have nothing but letters, which are not drawn here.
    let is_seen = pixels.pixels().iter().any(|pixel| pixel.alpha() > 0);
    is_seen.then(|| pixels.take_demultiplied())
}

#[cfg(test)]
mod tests {
    use resvg::tiny_skia::Pixmap;

    use super::{draw, shrink};

    #[test]
    fn a_drawing_lies_in_the_middle() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><path d="M0 0h20v10H0z" fill="#6c39e2" fill-opacity=".5"/></svg>"##;
        let pixels = draw(svg, 40).unwrap();
        let dot = |x: usize, y: usize| &pixels[(y * 40 + x) * 4..][..4];
        assert_eq!(pixels.len(), 40 * 40 * 4);
        assert_eq!((dot(20, 5)[3], dot(20, 35)[3]), (0, 0));
        let [red, green, blue, opacity] = *dot(20, 20) else { panic!("it has four parts") };
        assert!(red.abs_diff(0x6C) < 3 && green.abs_diff(0x39) < 3 && blue.abs_diff(0xE2) < 3);
        assert!(opacity.abs_diff(128) < 2);
    }

    #[test]
    fn what_is_no_drawing_is_left_away() {
        assert!(draw(b"no picture", 16).is_none());
        assert!(draw(b"<svg xmlns='http://www.w3.org/2000/svg' width='0' height='0'/>", 16).is_none());
        let letters = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><text y='9'>X</text></svg>";
        assert!(draw(letters, 16).is_none());
    }

    #[test]
    fn a_large_picture_becomes_a_small_one() {
        // White and black in turn, so that every pixel that is left out shows.
        let mut large = Pixmap::new(256, 128).unwrap();
        for (at, pixel) in large.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            pixel.copy_from_slice(if (at / 256 + at) % 2 == 0 { &[255; 4] } else { &[0, 0, 0, 255] });
        }
        let small = shrink(&large.encode_png().unwrap(), 30).unwrap();
        let dot = |x: usize, y: usize| &small[(y * 30 + x) * 4..][..4];
        assert_eq!((small.len(), dot(15, 2)[3], dot(15, 27)[3]), (30 * 30 * 4, 0, 0));
        assert!(dot(15, 15)[0].abs_diff(128) < 3 && dot(15, 15)[3] > 250, "{:?}", dot(15, 15));
        assert!(shrink(b"\x89PNG\r\n\x1a\nno picture at all", 30).is_none());
    }
}
