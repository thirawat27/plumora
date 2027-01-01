//! Pictures in many colors, such as the icons of programs. They become pixels in the size in which they are shown.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use alovira::{Color, Id, ImageId, Rect, Ui, vec2};
use plumora_link::Pixels;
use resvg::tiny_skia::{ColorU8, FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};
use resvg::usvg::{ImageHrefResolver, Options, Resolvers, Tree};

/// A drawing of ours in SVG, and its name, which no other one has.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Picture {
    pub name: &'static str,
    pub svg: &'static [u8],
}

/// For a program that has no icon.
pub const PROGRAM: Picture = Picture { name: "program", svg: include_bytes!("../../../assets/icons/program.svg") };

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Icon {
    Drawing(Picture),
    /// A PNG or SVG on the disk. The number is another one when there may be something else in it.
    File(Arc<Path>, u32),
    /// What a program has sent.
    Pixels(Arc<Pixels>),
}

/// Draws it as large as there is room, in the middle.
pub fn show_picture(ui: &mut Ui, place: Rect, picture: Picture) {
    show(ui, place, ("picture", picture.name), |size| draw(picture.svg, size));
}

/// Fills the place with it, cut where it is too long. It is drawn once, so this is only for small places.
pub fn show_cover(ui: &mut Ui, place: Rect, corners: f32, picture: Picture) {
    const SIZE: (u32, u32) = (640, 360);
    let id = Id::new(("cover", picture.name));
    let known: Option<ImageId> = ui.ctx.get(id);
    let image = known.or_else(|| {
        let image = cover(picture.svg, SIZE).and_then(|rgba| ui.ctx.add_image(SIZE.0, SIZE.1, rgba));
        ui.ctx.set(id, image);
        image
    });
    if let Some(image) = image {
        let (wide, high) = (place.width() / SIZE.0 as f32, place.height() / SIZE.1 as f32);
        let most = wide.max(high);
        let part = Rect::from_center_size(vec2(0.5, 0.5), vec2(wide / most, high / most));
        ui.painter().image_part(place, corners, image, part, Color::WHITE);
    }
}

/// The icon of a sign. It can become another one at any time, so each `slot` has only one image. What has a single color
/// was made for bars of one color, and gets that of the texts.
pub fn show_sign(ui: &mut Ui, place: Rect, slot: impl std::hash::Hash, icon: &Icon) {
    let size = (place.width().min(place.height()) * ui.ctx.pixels_per_point()).round().max(1.0) as u32;
    let ink = ui.surface.text();
    let bytes = [ink.r, ink.g, ink.b].map(|part| (part * 255.0).round() as u8);
    let (id, is) = (Id::new(("sign", slot)), Id::new((icon, size, bytes)));
    let known: Option<(ImageId, Id)> = ui.ctx.get(id);
    let image = match known {
        Some((image, shown)) if shown == is => image,
        _ => {
            let Some(mut rgba) = pixels_of(icon, size).or_else(|| draw(PROGRAM.svg, size)) else { return };
            paint(&mut rgba, bytes);
            let image = match known {
                Some((image, _)) if ui.ctx.update_image(image, size, size, rgba.clone()) => Some(image),
                _ => ui.ctx.add_image(size, size, rgba),
            };
            let Some(image) = image else { return };
            ui.ctx.set(id, Some((image, is)));
            image
        }
    };
    ui.painter().image(place, 0.0, image);
}

/// Gives a picture this color, if it has only one, and no other than a gray.
fn paint(rgba: &mut [u8], ink: [u8; 3]) {
    const NEAR: u8 = 24;
    let (mut least, mut most) = (u8::MAX, 0);
    // The color of what is hardly seen is not exact.
    for [colors @ .., _] in rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] > 64) {
        let (low, high) = (colors.iter().min(), colors.iter().max());
        let (low, high) = (low.map_or(0, |it| *it), high.map_or(0, |it| *it));
        if high - low > NEAR {
            return;
        }
        (least, most) = (least.min(low), most.max(high));
    }
    if most.saturating_sub(least) <= NEAR {
        rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[..3].copy_from_slice(&ink));
    }
}

/// Red, green, blue and opacity of an icon in a square of this size, such as for a picture that Alovira does not draw.
pub fn icon_pixels(icon: &Icon, size: u32) -> Option<Vec<u8>> {
    pixels_of(icon, size).or_else(|| draw(PROGRAM.svg, size))
}

fn pixels_of(icon: &Icon, size: u32) -> Option<Vec<u8>> {
    match icon {
        Icon::Drawing(picture) => draw(picture.svg, size),
        Icon::File(path, _) => {
            let bytes = read(path)?;
            if bytes.starts_with(PNG) {
                return shrink(&bytes, size);
            }
            match crate::xpm::pixels(&bytes) {
                Some((whole, pixels)) => bare(whole, &pixels, size),
                None => draw(&bytes, size),
            }
        }
        Icon::Pixels(pixels) => bare(pixels.size, &pixels.bytes, size),
    }
}

/// From pixels whose colors are not multiplied with their opacity.
fn bare((wide, high): (u32, u32), bytes: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut picture = Pixmap::new(wide, high)?;
    if picture.data().len() != bytes.len() {
        return None;
    }
    picture.data_mut().copy_from_slice(bytes);
    for [colors @ .., clear] in picture.data_mut().as_chunks_mut::<4>().0 {
        let part = |color: u8| ((u16::from(color) * u16::from(*clear) + 127) / 255) as u8;
        *colors = colors.map(part);
    }
    fit(picture, size)
}

/// The same with an icon. One that cannot be read becomes that of any program.
pub fn show_icon(ui: &mut Ui, place: Rect, icon: &Icon) {
    match icon {
        Icon::Drawing(picture) => show_picture(ui, place, *picture),
        Icon::File(..) | Icon::Pixels(_) => {
            if !show(ui, place, ("icon", icon), |size| pixels_of(icon, size)) {
                show_picture(ui, place, PROGRAM);
            }
        }
    }
}

/// The same with round corners, such as for the picture of a person. A photo fills the place, and has an edge that is seen
/// also where it is as white as what lies under it. Whether it can be read.
pub fn show_face(ui: &mut Ui, place: Rect, corners: f32, icon: &Icon) -> bool {
    let own = |size| match icon {
        Icon::File(path, _) => photo(path, (size, size)),
        _ => None,
    };
    let Some(is_full) =
        show_round(ui, place, corners, ("face", icon), |size| filling(icon, size).or_else(|| own(size)))
    else {
        return false;
    };
    if is_full {
        let edge = ui.surface.text().fade(0.14);
        ui.painter().stroke(place, corners, 1.0, edge);
    }
    true
}

/// A picture without any hole is cut to the square. One with a shape of its own, such as an icon, keeps all of it.
fn filling(icon: &Icon, size: u32) -> Option<Vec<u8>> {
    let all = pixels_of(icon, size)?;
    let is_seen = |x: u32, y: u32| all[((y * size + x) * 4 + 3) as usize] > 250;
    let middle = size / 2;
    let long = |is: &dyn Fn(u32) -> bool| (0..size).filter(|at| is(*at)).count() as u32;
    let (wide, high) = (long(&|x| is_seen(x, middle)), long(&|y| is_seen(middle, y)));
    let count = all.iter().skip(3).step_by(4).filter(|opacity| **opacity > 250).count() as u32;
    let short = wide.min(high);
    // Longer than this, and nobody knows from the part what it is.
    if short * 5 < size || short == size || count < wide * high {
        return Some(all);
    }
    // One more for the edge, where it is only half a pixel.
    let large = (size * size).div_ceil(short - 1);
    let from = (large - size) / 2;
    let all = pixels_of(icon, large)?;
    let line = |y: u32| {
        let first = (((from + y) * large + from) * 4) as usize;
        all[first..first + (size * 4) as usize].iter().copied()
    };
    Some((0..size).flat_map(line).collect())
}

fn show(ui: &mut Ui, place: Rect, name: impl std::hash::Hash, draw: impl Fn(u32) -> Option<Vec<u8>>) -> bool {
    show_round(ui, place, 0.0, name, draw).is_some()
}

/// Whether there is no hole in it, if there is something to see.
fn show_round(
    ui: &mut Ui,
    place: Rect,
    corners: f32,
    name: impl std::hash::Hash,
    draw: impl Fn(u32) -> Option<Vec<u8>>,
) -> Option<bool> {
    let pixels = (place.width().min(place.height()) * ui.ctx.pixels_per_point()).round();
    if pixels < 1.0 {
        return Some(false);
    }
    // The pixels stay with the context, once for each size.
    let id = Id::new((name, pixels as u32));
    let image: Option<(ImageId, bool)> = match ui.ctx.get(id) {
        Some(known) => known,
        None => {
            let image = draw(pixels as u32).and_then(|rgba| {
                let is_full = rgba.iter().skip(3).step_by(4).all(|opacity| *opacity > 250);
                Some((ui.ctx.add_image(pixels as u32, pixels as u32, rgba)?, is_full))
            });
            ui.ctx.set(id, Some(image));
            image
        }
    };
    let (image, is_full) = image?;
    ui.painter().image(place, corners, image);
    Some(is_full)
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
    fit(Pixmap::decode_png(png).ok()?, size)
}

/// Nobody has a larger photo, but a film has the name of a picture sometimes.
const LARGEST_PHOTO: u64 = 128 << 20;

/// Cut to this size, whatever kind of picture it is. Its name does not count: the one of a person is called `.face`.
pub(crate) fn photo(path: &Path, size: (u32, u32)) -> Option<Vec<u8>> {
    let is_seen = |pixels: &Vec<u8>| pixels.iter().skip(3).step_by(4).any(|opacity| *opacity > 0);
    fill(&around(photo_bytes(path)?, size, "slice")?, size).filter(is_seen)
}

/// More pixels would need more memory than a file is worth that nobody has opened.
const MOST_PIXELS: usize = 120_000_000;

/// All of it, with no side longer than this, and its size then. A small one stays as it is.
pub(crate) fn fitted(path: &Path, most: u32) -> Option<((u32, u32), Vec<u8>)> {
    let bytes = photo_bytes(path)?;
    // Only a drawing has no size of its own in pixels.
    let most = match imagesize::blob_size(&bytes) {
        Ok(size) if size.width.saturating_mul(size.height) > MOST_PIXELS => return None,
        Ok(size) => most.min(u32::try_from(size.width.max(size.height)).ok()?.max(1)),
        Err(_) => most,
    };
    let tree = around(bytes, (most, most), "meet")?;
    let seen = tree.root().abs_bounding_box()?;
    let long = |long: f32| (long.round() as u32).clamp(1, most);
    let size = (long(seen.width()), long(seen.height()));
    let mut pixels = Pixmap::new(size.0, size.1)?;
    let (x, y) = (size.0 as f32 / seen.width(), size.1 as f32 / seen.height());
    let place = Transform::from_scale(x, y).pre_translate(-seen.left(), -seen.top());
    resvg::render(&tree, place, &mut pixels.as_mut());
    let is_seen = pixels.pixels().iter().any(|pixel| pixel.alpha() > 0);
    is_seen.then(|| (size, pixels.take_demultiplied()))
}

fn photo_bytes(path: &Path) -> Option<Vec<u8>> {
    // Another kind of file, such as a pipe, could never end.
    path.metadata().ok().filter(|it| it.is_file() && it.len() <= LARGEST_PHOTO)?;
    std::fs::read(path).ok()
}

/// A drawing with nothing but this photo. As a part of it, it is cut or made smaller.
fn around(bytes: Vec<u8>, (width, height): (u32, u32), how: &str) -> Option<Tree> {
    let bytes = Arc::new(bytes);
    let look = ImageHrefResolver::default_data_resolver();
    let resolvers = Resolvers {
        image_href: ImageHrefResolver {
            // With this word it looks what it is.
            resolve_string: Box::new(move |_, options, resolvers| {
                look("text/plain", bytes.clone(), options, resolvers)
            }),
            ..ImageHrefResolver::default()
        },
    };
    let around = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}'><image width='{width}' \
         height='{height}' preserveAspectRatio='xMidYMid {how}' href='photo'/></svg>"
    );
    Tree::from_data(around.as_bytes(), &Options::default(), &resolvers).ok()
}

/// Pixels as a file, each with its red, green, blue and opacity. Nothing if there are too few of them.
pub fn png((width, height): (u32, u32), mut pixels: Vec<u8>) -> Option<Vec<u8>> {
    for pixel in pixels.as_chunks_mut::<4>().0.iter_mut().filter(|pixel| pixel[3] < u8::MAX) {
        let color = ColorU8::from_rgba(pixel[0], pixel[1], pixel[2], pixel[3]).premultiply();
        *pixel = [color.red(), color.green(), color.blue(), color.alpha()];
    }
    Pixmap::from_vec(pixels, IntSize::from_wh(width, height)?)?.encode_png().ok()
}

/// A picture as a small square in PNG, for a person.
pub fn portrait(path: &Path, side: u32) -> Option<Vec<u8>> {
    let mut pixels = Pixmap::new(side, side)?;
    let is = photo(path, (side, side))?;
    for (pixel, is) in pixels.pixels_mut().iter_mut().zip(is.as_chunks::<4>().0) {
        *pixel = ColorU8::from_rgba(is[0], is[1], is[2], is[3]).premultiply();
    }
    pixels.encode_png().ok()
}

/// In the middle of a square.
fn fit(mut picture: Pixmap, size: u32) -> Option<Vec<u8>> {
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

/// So large that nothing of the place stays free, with its middle in the middle.
pub(crate) fn cover(svg: &[u8], size: (u32, u32)) -> Option<Vec<u8>> {
    fill(&Tree::from_data(svg, &Options::default(), &Resolvers::default()).ok()?, size)
}

fn fill(tree: &Tree, (width, height): (u32, u32)) -> Option<Vec<u8>> {
    let mut pixels = Pixmap::new(width, height)?;
    let (width, height, own) = (width as f32, height as f32, tree.size());
    let scale = (width / own.width()).max(height / own.height());
    let away = |room: f32, long: f32| (room - long * scale) / 2.0;
    let place = Transform::from_translate(away(width, own.width()), away(height, own.height()));
    resvg::render(tree, place.pre_scale(scale, scale), &mut pixels.as_mut());
    Some(pixels.take_demultiplied())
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

    use plumora_link::Pixels;

    use super::{Icon, draw, filling, fitted, paint, pixels_of, png, shrink};

    #[test]
    fn a_photo_fills_its_place_and_an_icon_keeps_its_shape() {
        let icon = |size: (u32, u32), clear: usize| {
            let mut bytes = [200, 100, 50, 255].repeat((size.0 * size.1) as usize);
            bytes[clear * 4 + 3] = 0;
            bytes[3] = if clear == 0 { 255 } else { bytes[3] };
            Icon::Pixels(std::sync::Arc::new(Pixels { size, bytes }))
        };
        let holes = |icon: &Icon| filling(icon, 44).unwrap().iter().skip(3).step_by(4).filter(|it| **it < 250).count();
        assert_eq!([holes(&icon((640, 400), 0)), holes(&icon((400, 640), 0)), holes(&icon((44, 44), 0))], [0, 0, 0]);
        // A flag with a hole, and a line of letters.
        assert!(holes(&icon((44, 22), 300)) > 900 && holes(&icon((600, 40), 0)) > 900);
    }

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
    fn what_has_one_color_gets_that_of_the_texts() {
        let one = [250, 250, 250, 255, 0, 0, 0, 3, 240, 240, 240, 90];
        let mut painted = one;
        paint(&mut painted, [1, 2, 3]);
        assert_eq!(painted, [1, 2, 3, 255, 1, 2, 3, 3, 1, 2, 3, 90]);
        for colorful in [[250, 0, 0, 255, 250, 0, 0, 255], [0, 0, 0, 255, 255, 255, 255, 255]] {
            let mut same = colorful;
            paint(&mut same, [1, 2, 3]);
            assert_eq!(same, colorful);
        }
    }

    #[test]
    fn the_pixels_of_a_program_are_an_icon() {
        let pixels = |bytes: Vec<u8>| Icon::Pixels(Pixels { size: (2, 2), bytes }.into());
        let shown = pixels_of(&pixels([200, 100, 50, 128].repeat(4)), 2).unwrap();
        assert!(
            shown.iter().zip([200, 100, 50, 128].repeat(4)).all(|(is, wanted)| is.abs_diff(wanted) < 3),
            "{shown:?}"
        );
        assert!(pixels_of(&pixels(vec![1; 5]), 2).is_none());
    }

    #[test]
    fn pixels_become_a_file() {
        let pixels = [[255, 0, 0, 255], [0, 200, 0, 128]].concat();
        let read = Pixmap::decode_png(&png((2, 1), pixels.clone()).unwrap()).unwrap();
        assert_eq!((read.width(), read.data()), (2, &[255, 0, 0, 255, 0, 100, 0, 128][..]));
        assert!(png((3, 1), pixels).is_none());
    }

    #[test]
    fn a_photo_keeps_its_form() {
        let path = std::env::temp_dir().join(format!("plumora-photo-{}", std::process::id()));
        let of = |size: (u32, u32), most| {
            let pixels = [200, 0, 0, 255].repeat((size.0 * size.1) as usize);
            std::fs::write(&path, png(size, pixels).unwrap()).unwrap();
            fitted(&path, most)
        };
        let (size, pixels) = of((400, 100), 200).unwrap();
        assert_eq!((size, pixels.len()), ((200, 50), 200 * 50 * 4));
        assert!(pixels.as_chunks::<4>().0.iter().all(|it| it[0] > 190 && it[3] > 250), "nothing is around it");
        assert_eq!(of((20, 40), 200).unwrap().0, (20, 40));
        std::fs::write(&path, "no picture").unwrap();
        assert!(fitted(&path, 100).is_none() && fitted("/none".as_ref(), 100).is_none());
        std::fs::remove_file(path).unwrap();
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
