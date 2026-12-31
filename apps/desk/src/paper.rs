//! What a wallpaper is, and its pixels.

use std::fs;
use std::path::PathBuf;

use alovira::Color;
use plumora_look::{Picture, picture};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

use crate::sky;

const LIGHT: Picture = picture!("wallpaper", "plumora-light");
const DARK: Picture = picture!("wallpaper", "plumora-dark");
/// Nobody has a larger photo, but a film has the name of a picture sometimes.
const LARGEST: u64 = 128 << 20;

/// Red, green, blue and opacity, row by row.
pub type Pixels = Vec<u8>;

#[derive(Clone, Debug, PartialEq)]
pub enum Paper {
    Own {
        dark: bool,
    },
    /// The sky at this part of the day.
    Sky(u32),
    Color(Color),
    File(PathBuf),
}

impl Paper {
    /// `name` is what the setting says.
    pub fn of(name: &str, dark: bool, time: (i8, i8)) -> Self {
        if let Some(color) = color(name) {
            return Self::Color(color);
        }
        match name {
            "Plumora" => Self::Own { dark },
            "Sky" => Self::Sky(sky::part_of_day(time)),
            path => {
                let path = path.strip_prefix("file://").unwrap_or(path);
                let home =
                    path.strip_prefix("~/").and_then(|rest| Some(PathBuf::from(std::env::var_os("HOME")?).join(rest)));
                Self::File(home.unwrap_or_else(|| path.into()))
            }
        }
    }

    /// A file that is not there.
    pub fn has_gone(&self) -> bool {
        matches!(self, Self::File(path) if !path.is_file())
    }
}

/// Such as `#6A57D5`.
fn color(name: &str) -> Option<Color> {
    let digits = name.strip_prefix('#').filter(|it| it.len() == 6 && it.bytes().all(|it| it.is_ascii_hexdigit()))?;
    u32::from_str_radix(digits, 16).ok().map(Color::hex)
}

/// What is there before the picture, and where there is none.
pub fn ground(paper: &Paper, dark: bool) -> Color {
    match paper {
        Paper::Color(color) => *color,
        _ if dark => Color::hex(0x1C1D2B),
        _ => Color::hex(0xDFE3F8),
    }
}

/// As large as the screen. Nothing for a color, and for what is no picture.
pub fn pixels(paper: &Paper, size: (u32, u32)) -> Option<Pixels> {
    match paper {
        Paper::Own { dark } => draw(if *dark { DARK.svg } else { LIGHT.svg }, size),
        Paper::Sky(part) => draw(sky::drawing(*part).as_bytes(), size),
        Paper::Color(_) => None,
        Paper::File(path) => {
            let is_file = fs::metadata(path).is_ok_and(|it| it.is_file() && it.len() <= LARGEST);
            let path = path.to_str().filter(|_| is_file)?;
            let escaped = path.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
            // As a part of a drawing it is cut to the screen, whatever kind of picture it is.
            let (width, height) = size;
            let around = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}'><image width='{width}' \
                 height='{height}' preserveAspectRatio='xMidYMid slice' href=\"{escaped}\"/></svg>"
            );
            let is_seen = |pixels: &Pixels| pixels.iter().skip(3).step_by(4).any(|opacity| *opacity > 0);
            draw(around.as_bytes(), size).filter(is_seen)
        }
    }
}

/// So large that nothing of the screen stays free, with its middle in the middle.
fn draw(svg: &[u8], (width, height): (u32, u32)) -> Option<Pixels> {
    let tree = Tree::from_data(svg, &Options::default(), &Resolvers::default()).ok()?;
    let mut pixels = Pixmap::new(width, height)?;
    let (width, height, own) = (width as f32, height as f32, tree.size());
    let scale = (width / own.width()).max(height / own.height());
    let away = |room: f32, long: f32| (room - long * scale) / 2.0;
    let place = Transform::from_translate(away(width, own.width()), away(height, own.height()));
    resvg::render(&tree, place.pre_scale(scale, scale), &mut pixels.as_mut());
    Some(pixels.take_demultiplied())
}

#[cfg(test)]
mod tests {
    use alovira::Color;
    use resvg::tiny_skia::Pixmap;

    use super::{Paper, pixels};

    fn paper(name: &str) -> Paper {
        Paper::of(name, false, (12, 0))
    }

    #[test]
    fn a_setting_names_a_paper() {
        assert_eq!(paper("Plumora"), Paper::Own { dark: false });
        assert_eq!(paper("#6A57D5"), Paper::Color(Color::hex(0x6A57D5)));
        assert_eq!(paper("#12345"), Paper::File("#12345".into()));
        assert_eq!(paper("file:///a/b.jpg"), Paper::File("/a/b.jpg".into()));
        assert!(matches!(paper("Sky"), Paper::Sky(_)));
    }

    #[test]
    fn ours_fill_every_screen() {
        for (paper, size) in
            [(paper("Plumora"), (64, 200)), (Paper::Own { dark: true }, (320, 90)), (paper("Sky"), (99, 40))]
        {
            let pixels = pixels(&paper, size).unwrap();
            assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
            assert!(pixels.iter().skip(3).step_by(4).all(|opacity| *opacity == 255), "{paper:?}");
        }
    }

    #[test]
    fn a_photo_is_cut_and_not_squeezed() {
        let file = std::env::temp_dir().join(format!("plumora desk & {}.png", std::process::id()));
        // Red at the left, and blue at the right.
        let mut photo = Pixmap::new(400, 100).unwrap();
        for (at, pixel) in photo.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *pixel = if at % 400 < 200 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
        }
        photo.save_png(&file).unwrap();
        let seen = pixels(&Paper::File(file.clone()), (50, 50));
        std::fs::remove_file(&file).unwrap();
        let seen = seen.unwrap();
        let dot = |x: usize, y: usize| &seen[(y * 50 + x) * 4..][..4];
        assert_eq!((dot(5, 0), dot(45, 49)), (&[255, 0, 0, 255][..], &[0, 0, 255, 255][..]));
        assert!(!Paper::File(std::env::current_exe().unwrap()).has_gone());
        assert!(Paper::File(file.clone()).has_gone() && pixels(&Paper::File(file), (50, 50)).is_none());
        assert!(pixels(&paper("/"), (50, 50)).is_none());
    }
}
