//! One theme of icons, after its `index.theme`.

use std::path::{Component, Path, PathBuf};

use crate::entry::{Entry, Part};
use crate::files::text_of;

/// The theme that all others build on.
pub const LAST: &str = "hicolor";
/// No index is larger, and none names more folders.
const LARGEST: u64 = 4 << 20;
const MOST: usize = 4096;

pub struct Theme {
    /// The themes that have what this one has not.
    pub parents: Vec<String>,
    /// The folders with its icons.
    pub folders: Vec<(PathBuf, Size)>,
}

/// For which size the icons in a folder are.
pub struct Size {
    size: u32,
    is_scalable: bool,
    least: u32,
    most: u32,
    scale: u32,
}

impl Theme {
    /// `bases` are folders with themes. A theme can be in several of them, and the first index counts.
    pub fn read(name: &str, bases: &[PathBuf]) -> Option<Self> {
        if !is_inside(name) || name.contains('/') {
            return None;
        }
        let places: Vec<PathBuf> = bases.iter().map(|it| it.join(name)).filter(|it| it.is_dir()).collect();
        let index = places.iter().find_map(|it| text_of(&it.join("index.theme"), LARGEST));
        // Programs put icons there also where nobody has installed the theme itself.
        let index = index.or_else(|| (name == LAST && !places.is_empty()).then(usual))?;
        let entry = Entry::read(&index);
        let part = entry.part("Icon Theme")?;
        let names = |key: &str| part.raw(key).unwrap_or_default().split(',').map(str::trim).filter(|it| !it.is_empty());
        let mut folders = Vec::new();
        for name in names("Directories").chain(names("ScaledDirectories")).take(MOST).filter(|it| is_inside(it)) {
            let Some(part) = entry.part(name) else { continue };
            folders.extend(places.iter().filter_map(|it| Some((it.join(name), Size::read(part)?))));
        }
        Some(Self { parents: names("Inherits").map(str::to_string).collect(), folders })
    }
}

impl Size {
    fn read(part: &Part) -> Option<Self> {
        let size = part.number("Size")?;
        let scale = part.number("Scale").unwrap_or(1).max(1);
        let (least, most) = match part.raw("Type") {
            Some("Fixed") => (size, size),
            Some("Scalable") => (part.number("MinSize").unwrap_or(size), part.number("MaxSize").unwrap_or(size)),
            _ => {
                let more = part.number("Threshold").unwrap_or(2);
                (size.saturating_sub(more), size.saturating_add(more))
            }
        };
        Some(Self { size, is_scalable: part.raw("Type") == Some("Scalable"), least, most, scale })
    }

    /// The smaller, the better for an icon of so many pixels. An icon that is too large looks better than one that is
    /// too small by as much.
    pub fn distance(&self, pixels: u32) -> (u32, bool, u32) {
        let (least, most) = (self.least.saturating_mul(self.scale), self.most.saturating_mul(self.scale));
        if (least..=most).contains(&pixels) {
            return (0, false, self.scale);
        }
        let is_small = pixels > most;
        let edge = match (self.is_scalable, is_small) {
            (true, true) => most,
            (true, false) => least,
            (false, _) => self.size.saturating_mul(self.scale),
        };
        (pixels.abs_diff(edge), is_small, self.scale)
    }
}

/// Whether a name leads to something in the same folder.
fn is_inside(name: &str) -> bool {
    !name.is_empty() && Path::new(name).components().all(|it| matches!(it, Component::Normal(_)))
}

/// What the index of the last theme says about programs.
fn usual() -> String {
    let sizes = [16, 22, 24, 32, 36, 48, 64, 72, 96, 128, 192, 256, 512];
    let names: Vec<String> = sizes.iter().map(|it| format!("{it}x{it}/apps")).collect();
    let mut index = format!("[Icon Theme]\nDirectories={},scalable/apps\n", names.join(","));
    for (name, size) in names.iter().zip(sizes) {
        index += &format!("[{name}]\nSize={size}\n");
    }
    index + "[scalable/apps]\nSize=128\nType=Scalable\nMinSize=8\nMaxSize=512\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(lines: &str) -> Size {
        let text = format!("[a]\n{lines}");
        Size::read(Entry::read(&text).part("a").unwrap()).unwrap()
    }

    #[test]
    fn a_size_fits_as_its_kind_says() {
        let plain = size("Size=48");
        assert_eq!([46, 48, 50].map(|it| plain.distance(it).0), [0; 3]);
        assert_eq!((plain.distance(44).0, plain.distance(52).0), (4, 4));
        let fixed = size("Size=48\nType=Fixed");
        assert_eq!((fixed.distance(48).0, fixed.distance(47).0), (0, 1));
        let scalable = size("Size=48\nType=Scalable\nMinSize=16\nMaxSize=256");
        assert_eq!([8, 16, 256, 300].map(|it| scalable.distance(it).0), [8, 0, 0, 44]);
        let double = size("Size=24\nScale=2\nType=Fixed");
        assert_eq!(double.distance(48), (0, false, 2));
        assert!(size("Size=64\nType=Fixed").distance(48) < size("Size=32\nType=Fixed").distance(48));
        assert_eq!(size("Size=4294967295\nScale=9").distance(1).0, u32::MAX - 1);
    }

    #[test]
    fn names_do_not_lead_out_of_a_theme() {
        assert!(["a", "16x16/apps"].iter().all(|it| is_inside(it)));
        assert!(!["", "..", "/etc", "a/../../b", "./a"].iter().any(|it| is_inside(it)));
    }
}
