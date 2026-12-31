//! Drawings in many colors, such as the icons of programs. They are SVG, and become pixels in the size in which they are
//! shown.

use alovira::{Id, ImageId, Rect, Ui};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

/// A drawing and its name, which no other one has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Picture {
    pub name: &'static str,
    pub svg: &'static [u8],
}

/// Draws it as large as there is room, in the middle.
pub fn show_picture(ui: &mut Ui, place: Rect, picture: Picture) {
    let pixels = (place.width().min(place.height()) * ui.ctx.pixels_per_point()).round();
    if pixels < 1.0 {
        return;
    }
    // The pixels stay with the context, once for each size.
    let id = Id::new(("picture", picture.name, pixels as u32));
    let image: Option<ImageId> = match ui.ctx.get(id) {
        Some(known) => known,
        None => {
            let image = draw(picture.svg, pixels as u32);
            let image = image.and_then(|rgba| ui.ctx.add_image(pixels as u32, pixels as u32, rgba));
            ui.ctx.set(id, Some(image));
            image
        }
    };
    if let Some(image) = image {
        ui.painter().image(place, 0.0, image);
    }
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
    Some(pixels.take_demultiplied())
}

#[cfg(test)]
mod tests {
    use super::draw;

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
    }
}
