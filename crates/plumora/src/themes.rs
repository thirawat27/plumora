//! The icons, the pointers and the looks for programs that others have made: which ones there are, what they
//! look like in small, and how a new one comes from an archive. Ours have no name in the settings.

use crate::apps;
use crate::folders;
use crate::style::{Style, read_color};
use crate::unpack::{THEME, unpack};
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

/// What a theme can be.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Icons,
    Pointers,
    Programs,
}

/// A theme that is there, in the light and the dark form if it has two.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    pub look: Look,
}

/// What a theme looks like in small.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// A picture as PNG.
    Picture(PathBuf),
    /// The ground of a window, that of a list, the letters and what is chosen.
    Colors([u32; 4]),
    Unknown,
}

/// The programs of GTK have these two in themselves.
const BUILT_IN: [&str; 2] = ["Adwaita", "Adwaita-dark"];
/// Names behind that of a theme for its two forms.
const DARK: [&str; 2] = ["-Dark", "-dark"];
const LIGHT: [&str; 2] = ["-Light", "-light"];
/// The size of the icons that we look for, and that of a pointer to show.
const SIZE: u32 = 64;
const POINTER: u32 = 48;

impl Kind {
    /// The folders with themes. What the person has put there comes first.
    fn folders(self) -> Vec<PathBuf> {
        let (name, old) = if self == Self::Programs { ("themes", ".themes") } else { ("icons", ".icons") };
        let system = ["/usr/local/share", "/usr/share"].map(|folder| Path::new(folder).join(name));
        let own = [folders::data().map(|folder| folder.join(name)), folders::in_home(old)];
        own.into_iter().flatten().chain(system).collect()
    }

    fn fits(self, folder: &Path) -> bool {
        match self {
            Self::Icons => icon_folders(folder).is_some_and(|folders| !folders.is_empty()),
            Self::Pointers => pointer_in(folder).is_some(),
            Self::Programs => css_in(folder).is_some(),
        }
    }

    fn find(self, name: &str) -> Option<PathBuf> {
        if !is_name(name) {
            return None;
        }
        self.folders().into_iter().map(|folder| folder.join(name)).find(|folder| self.fits(folder))
    }

    pub fn is_there(self, name: &str) -> bool {
        self == Self::Programs && BUILT_IN.contains(&name) || self.find(name).is_some()
    }

    /// The form of a theme for a light or a dark desktop. One that is gone has none.
    pub fn form(self, name: &str, dark: bool) -> Option<String> {
        if name.is_empty() {
            return None;
        }
        // A dark pointer is one that somebody likes, whatever is behind it.
        if self == Self::Pointers {
            return self.is_there(name).then(|| name.to_string());
        }
        let stem = stem(name);
        let ends: &[&str] = if dark { &DARK } else { &["-Light", "-light", ""] };
        let forms = ends.iter().map(|end| format!("{stem}{end}")).chain([name.to_string()]);
        forms.into_iter().find(|name| self.is_there(name))
    }

    /// All that are there, without ours. Two forms of one theme are one.
    pub fn all(self) -> Vec<Theme> {
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut take = |name: String| {
            let stem = if self == Self::Pointers { &name } else { stem(&name) }.to_string();
            // The name without an end is the best one for both forms.
            let known = names.entry(stem.to_lowercase()).or_insert_with(|| name.clone());
            if name == stem {
                *known = name;
            }
        };
        if self == Self::Programs {
            take(BUILT_IN[0].to_string());
        }
        let mut seen = HashSet::new();
        for file in
            self.folders().iter().flat_map(|folder| fs::read_dir(folder).into_iter().flatten().flatten())
        {
            let Some(name) = file.file_name().to_str().map(str::to_string) else { continue };
            let is_other =
                is_name(&name) && !is_ours(&name) && !["hicolor", "default"].contains(&name.as_str());
            if is_other && seen.insert(name.clone()) && self.fits(&file.path()) {
                take(name);
            }
        }
        let look = |name: String| Theme { look: self.look(&name), name };
        names.into_values().map(look).collect()
    }

    fn look(self, name: &str) -> Look {
        if self == Self::Programs && name == BUILT_IN[0] {
            return Look::Colors([0xF6F5F4, 0xFFFFFF, 0x2E3436, 0x3584E4]);
        }
        let Some(folder) = self.find(name) else { return Look::Unknown };
        let picture = match self {
            Self::Icons => {
                let theme = Icons::of(name);
                let names = ["folder", "inode-directory", "user-home"];
                names.iter().find_map(|name| theme.find(name)).and_then(|file| apps::as_png(&file))
            }
            Self::Pointers => pointer_in(&folder).and_then(|file| picture_of_pointer(&file)),
            Self::Programs => {
                return css_in(&folder).and_then(|file| colors(&file)).map_or(Look::Unknown, Look::Colors);
            }
        };
        picture.map_or(Look::Unknown, Look::Picture)
    }
}

/// Names go into the files and the settings of others.
pub fn is_name(name: &str) -> bool {
    name.len() <= 100
        && name.starts_with(|first: char| first.is_alphanumeric())
        && name.chars().all(|c| c.is_alphanumeric() || " -_.+()".contains(c))
}

/// We make and delete themes with this name.
fn is_ours(name: &str) -> bool {
    name == "Plumora" || name.starts_with("Plumora-")
}

fn stem(name: &str) -> &str {
    DARK.iter()
        .chain(&LIGHT)
        .find_map(|end| name.strip_suffix(end))
        .filter(|stem| !stem.is_empty())
        .unwrap_or(name)
}

/// A file of a theme that is not larger than it can be.
fn small_file(path: &Path, most: u64) -> Option<Vec<u8>> {
    crate::files::read_small(path, most).ok()
}

/// Whether a name in a file of a theme leads to something in that theme.
fn is_inside(name: &str) -> bool {
    Path::new(name).components().all(|part| matches!(part, std::path::Component::Normal(_)))
}

fn small_text(path: &Path) -> Option<String> {
    small_file(path, 2 << 20).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

// ---- Icons

/// A folder in a theme of icons.
#[derive(Clone, Debug, PartialEq)]
struct Drawer {
    path: PathBuf,
    /// For what its icons are, such as `Applications`.
    context: String,
    /// How badly its size fits.
    distance: u32,
}

/// The folders with icons that `index.theme` names, those with the best size first.
fn icon_folders(folder: &Path) -> Option<Vec<Drawer>> {
    Some(drawers(folder, &small_text(&folder.join("index.theme"))?))
}

fn drawers(folder: &Path, index: &str) -> Vec<Drawer> {
    const MOST: usize = 2000;
    let (mut names, mut parts): (Vec<&str>, BTreeMap<&str, BTreeMap<&str, &str>>) = Default::default();
    let mut part = "";
    for line in index.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            part = name;
        } else if let Some((key, value)) = line.split_once('=') {
            let (key, value) = (key.trim(), value.trim());
            if part == "Icon Theme" && key == "Directories" {
                names = value.split(',').map(str::trim).filter(|name| !name.is_empty()).take(MOST).collect();
            } else if part != "Icon Theme" {
                parts.entry(part).or_default().insert(key, value);
            }
        }
    }
    let drawer = |name: &str| {
        let values = parts.get(name).filter(|_| is_inside(name))?;
        let number = |key: &str| values.get(key).and_then(|value| value.parse::<u32>().ok());
        let size = number("Size")?;
        let is_scalable = values.get("Type").is_some_and(|kind| *kind == "Scalable");
        let (least, most) = if is_scalable {
            (number("MinSize").unwrap_or(size), number("MaxSize").unwrap_or(size))
        } else {
            (size, size)
        };
        // One that is too small looks worse than one that is too large.
        let distance = if most < SIZE { (SIZE - most) * 4 } else { least.saturating_sub(SIZE) };
        let context = values.get("Context").copied().unwrap_or_default().to_string();
        Some(Drawer { path: folder.join(name), context, distance })
    };
    let mut drawers: Vec<Drawer> = names.into_iter().filter_map(drawer).collect();
    drawers.sort_by_key(|drawer| drawer.distance);
    drawers
}

/// The themes from which this one takes what it has not got itself.
fn parents(folder: &Path) -> Vec<String> {
    let index = small_text(&folder.join("index.theme")).unwrap_or_default();
    let line =
        index.lines().find_map(|line| line.trim().strip_prefix("Inherits")?.trim_start().strip_prefix('='));
    line.unwrap_or_default().split(',').map(|name| name.trim().to_string()).collect()
}

/// A theme of icons with those that it builds on, up to ours and that which all have.
#[derive(Debug, Default)]
pub struct Icons {
    drawers: Vec<Vec<Drawer>>,
}

impl Icons {
    fn of(name: &str) -> Self {
        const MOST: usize = 8;
        let (mut next, mut seen, mut drawers) = (vec![name.to_string()], HashSet::new(), Vec::new());
        while let Some(name) = next.pop() {
            // The last ones have what no theme needs to say.
            let is_end = ["hicolor", "gnome"].contains(&name.as_str()) || is_ours(&name);
            if seen.len() >= MOST || is_end || !seen.insert(name.clone()) {
                continue;
            }
            if let Some(folder) = Kind::Icons.find(&name) {
                drawers.push(icon_folders(&folder).unwrap_or_default());
                next.extend(parents(&folder).into_iter().rev());
            }
        }
        Self { drawers }
    }

    fn find(&self, name: &str) -> Option<PathBuf> {
        self.find_in(name, |_| true)
    }

    fn find_in(&self, name: &str, fits: impl Fn(&str) -> bool) -> Option<PathBuf> {
        if name.is_empty() || name.contains('/') || name.starts_with('.') {
            return None;
        }
        let files = [format!("{name}.svg"), format!("{name}.png")];
        let drawers = self.drawers.iter().flatten().filter(|drawer| fits(&drawer.context));
        drawers.flat_map(|drawer| files.iter().map(|file| drawer.path.join(file))).find(|file| file.is_file())
    }
}

/// The icons that the person has chosen, once somebody has asked for one.
static CHOSEN: RwLock<Option<Arc<Icons>>> = RwLock::new(None);

/// Takes the icons of this theme from now on, or ours without one.
pub fn use_icons(name: Option<&str>) {
    let icons = Arc::new(name.map(Icons::of).unwrap_or_default());
    *CHOSEN.write().unwrap_or_else(PoisonError::into_inner) = Some(icons);
}

fn chosen() -> Arc<Icons> {
    if let Some(icons) = &*CHOSEN.read().unwrap_or_else(PoisonError::into_inner) {
        return icons.clone();
    }
    let style = Style::read();
    let is_other = !style.icon_theme.is_empty();
    let name = is_other.then(|| Kind::Icons.form(&style.icon_theme, crate::look::is_dark())).flatten();
    use_icons(name.as_deref());
    chosen()
}

/// The icon of a program in the theme that the person has chosen, if there is one.
pub fn icon(name: &str) -> Option<PathBuf> {
    chosen().find_in(name, |context| context.is_empty() || context.starts_with("App"))
}

/// The same for a folder, a disk or a kind of file.
pub fn drawing(name: &str) -> Option<PathBuf> {
    chosen().find(name)
}

// ---- Pointers

/// The file with the usual arrow.
fn pointer_in(folder: &Path) -> Option<PathBuf> {
    let files = ["left_ptr", "default", "arrow"].map(|name| folder.join("cursors").join(name));
    files.into_iter().find(|file| file.is_file())
}

/// Width, height and the pixels as RGBA of the first picture that is about as large as wanted, in the
/// format of libXcursor.
fn read_pointer(file: &[u8], wanted: u32) -> Option<(u32, u32, Vec<u8>)> {
    const PICTURE: u32 = 0xFFFD_0002;
    const MOST: u32 = 512;
    let word = |at: usize| {
        let bytes = file.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    if !file.starts_with(b"Xcur") {
        return None;
    }
    let count = word(12)?.min(4096) as usize;
    let entries = (0..count).filter_map(|index| {
        let at = 16 + 12 * index;
        Some((word(at)?, word(at + 4)?, word(at + 8)? as usize))
    });
    let pictures = entries.filter(|(kind, ..)| *kind == PICTURE);
    let (_, _, at) = pictures.min_by_key(|(_, size, _)| size.abs_diff(wanted))?;
    let (width, height) = (word(at.checked_add(16)?)?, word(at + 20)?);
    if !(1..=MOST).contains(&width) || !(1..=MOST).contains(&height) {
        return None;
    }
    let start = at + 36;
    let pixels = file.get(start..start + (width * height * 4) as usize)?;
    let pixels = pixels.as_chunks::<4>().0.iter().flat_map(|&[blue, green, red, alpha]| {
        // The colors are as strong as the pixel is solid.
        let part = |value: u8| (u32::from(value) * 255 / u32::from(alpha).max(1)).min(255) as u8;
        [part(red), part(green), part(blue), alpha]
    });
    Some((width, height, pixels.collect()))
}

/// The arrow as PNG, made once.
fn picture_of_pointer(file: &Path) -> Option<PathBuf> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    (file, file.metadata().ok()?.modified().ok()?).hash(&mut key);
    let folder = crate::folders::in_home(".cache/plumora/pointers")?;
    let picture = folder.join(format!("{:016x}.png", key.finish()));
    if !picture.metadata().is_ok_and(|picture| picture.len() > 0) {
        let (width, height, pixels) = read_pointer(&small_file(file, 32 << 20)?, POINTER)?;
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().ok()?.write_image_data(&pixels).ok()?;
        fs::create_dir_all(&folder).ok()?;
        undora_shared::files::write_whole(&picture, &bytes).ok()?;
    }
    Some(picture)
}

// ---- The look of programs

/// The file of a theme for GTK 3.
fn css_in(folder: &Path) -> Option<PathBuf> {
    let files = fs::read_dir(folder).ok()?.flatten();
    let is_theme = |name: &OsStr| name.to_str().is_some_and(|name| name.starts_with("gtk-3."));
    let mut files: Vec<PathBuf> =
        files.filter(|file| is_theme(&file.file_name())).map(|file| file.path().join("gtk.css")).collect();
    files.sort_unstable();
    files.into_iter().rev().find(|file| file.is_file())
}

/// The ground of a window, that of a list, the letters and what is chosen, if the theme names them.
fn colors(css: &Path) -> Option<[u32; 4]> {
    let mut text = small_text(css)?;
    // Many have only the names of other files in the first one.
    let folder = css.parent()?;
    let others: Vec<String> = text.lines().filter_map(imported).take(8).collect();
    // One that leads out of the theme is not even opened: it can be anything, also something without an end.
    for name in others.iter().filter(|name| is_inside(name)) {
        text += &small_text(&folder.join(name)).unwrap_or_default();
    }
    colors_in(&text)
}

fn imported(line: &str) -> Option<String> {
    let rest = line.trim().strip_prefix("@import")?;
    let name = rest.split(['"', '\'']).nth(1).or_else(|| rest.split(['(', ')']).nth(1))?;
    Some(name.to_string())
}

fn colors_in(css: &str) -> Option<[u32; 4]> {
    let lines = css.split([';', '\n']).filter_map(|line| line.trim().strip_prefix("@define-color"));
    let named: BTreeMap<&str, &str> =
        lines.filter_map(|line| line.trim().split_once(char::is_whitespace)).collect();
    fn value(named: &BTreeMap<&str, &str>, name: &str, depth: usize) -> Option<u32> {
        let text = named.get(name)?.trim();
        match text.strip_prefix('@') {
            Some(other) if depth > 0 => value(named, other, depth - 1),
            Some(_) => None,
            None => css_color(text),
        }
    }
    let first = |names: &[&str]| names.iter().find_map(|name| value(&named, name, 5));
    let ground = first(&["theme_bg_color", "bg_color", "window_bg_color"])?;
    let list = first(&["theme_base_color", "base_color", "view_bg_color"]).unwrap_or(ground);
    let light =
        |color: u32| (color >> 16 & 255) * 299 + (color >> 8 & 255) * 587 + (color & 255) * 114 > 128_000;
    let ink = if light(ground) { 0x26272C } else { 0xF4F4F8 };
    let ink = first(&["theme_fg_color", "theme_text_color", "fg_color", "window_fg_color"]).unwrap_or(ink);
    let mark = first(&["theme_selected_bg_color", "selected_bg_color", "accent_bg_color", "accent_color"]);
    Some([ground, list, ink, mark.unwrap_or(ink)])
}

/// `#aabbcc` or `rgb(1, 2, 3)`, also with a part that says how solid it is.
fn css_color(text: &str) -> Option<u32> {
    if text.starts_with('#') {
        return read_color(text);
    }
    let parts = text.strip_prefix("rgba(").or_else(|| text.strip_prefix("rgb("))?.strip_suffix(')')?;
    let mut parts = parts.split(',').map(|part| part.trim().parse::<f32>().ok());
    let mut next = || parts.next()?.map(|part| part.clamp(0.0, 255.0).round() as u32);
    Some(next()? << 16 | next()? << 8 | next()?)
}

// ---- New ones

/// Puts the themes of an archive among those of the person. Returns their kinds and names.
pub fn add(archive: &Path) -> Result<Vec<(Kind, String)>> {
    let share = folders::data().ok_or_else(|| Error::other("there is no home"))?;
    // On the same disk as the place where they go, so that they are there in one step.
    let new = share.join(".plumora-new");
    _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new)?;
    let added = unpack(archive, &new, THEME).and_then(|()| take_in(&new, archive, &share));
    _ = fs::remove_dir_all(&new);
    added
}

/// The kinds of what is in a folder. A theme of icons can have pointers too.
fn kinds(folder: &Path) -> Vec<Kind> {
    [Kind::Icons, Kind::Pointers, Kind::Programs].into_iter().filter(|kind| kind.fits(folder)).collect()
}

fn take_in(new: &Path, archive: &Path, share: &Path) -> Result<Vec<(Kind, String)>> {
    /// So deep the themes can lie in an archive, and so many of them.
    const DEPTH: usize = 3;
    const MOST: usize = 40;
    let mut found: Vec<(PathBuf, String, Vec<Kind>)> = Vec::new();
    let mut next = vec![(new.to_path_buf(), DEPTH)];
    while let Some((folder, depth)) = next.pop() {
        let kinds = kinds(&folder);
        if !kinds.is_empty() {
            // One whose files lie there without a folder is called like the archive.
            let named = if folder == new { archive } else { &folder };
            let name = named.file_name().and_then(OsStr::to_str).unwrap_or_default();
            let name = if folder == new {
                name.split(".tar").next().unwrap_or(name).trim_end_matches(".zip")
            } else {
                name
            };
            let name = name.to_string();
            if is_name(&name) && !is_ours(&name) {
                found.push((folder, name, kinds));
            }
            continue;
        }
        let folders =
            fs::read_dir(&folder)?.flatten().filter(|file| file.file_type().is_ok_and(|kind| kind.is_dir()));
        if depth > 0 {
            next.extend(folders.map(|file| (file.path(), depth - 1)));
        }
    }
    if found.is_empty() {
        return Err(Error::new(ErrorKind::InvalidData, "there is no theme in it"));
    }
    found.sort_by(|a, b| a.1.cmp(&b.1));
    let mut added = Vec::new();
    for (folder, name, kinds) in found.into_iter().take(MOST) {
        let is_for_programs = kinds.contains(&Kind::Programs);
        let place = share.join(if is_for_programs { "themes" } else { "icons" });
        fs::create_dir_all(&place)?;
        crate::files::change_places(&folder, &place.join(&name))?;
        // Icons are not looked for where the looks for programs are.
        let there = kinds.into_iter().filter(|kind| (*kind == Kind::Programs) == is_for_programs);
        added.extend(there.map(|kind| (kind, name.clone())));
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "[Icon Theme]\nName=A\nInherits=B, hicolor\nDirectories=16/apps,scalable/places,96/apps,../out,none\n\
         [16/apps]\nSize=16\nContext=Applications\nType=Fixed\n[scalable/places]\nSize=48\nMinSize=8\nMaxSize=512\n\
         Type=Scalable\nContext=Places\n[96/apps]\nSize=96\nContext=Applications\n[../out]\nSize=64\n";

    #[test]
    fn the_best_size_of_an_icon_comes_first() {
        let drawers = drawers(Path::new("/t"), INDEX);
        let paths: Vec<&str> = drawers.iter().map(|drawer| drawer.path.to_str().unwrap()).collect();
        // One folder leads out of the theme, and of another one nobody knows the size.
        assert_eq!(paths, ["/t/scalable/places", "/t/96/apps", "/t/16/apps"]);
        assert!(super::drawers(Path::new("/t"), "nonsense\n[a\n=\nDirectories=a").is_empty());
    }

    #[test]
    fn a_name_is_only_a_name() {
        assert!(["Papirus", "Papirus-Dark", "Nordic (blue)", "Мой"].into_iter().all(is_name));
        for name in ["", ".hidden", "..", "a/b", "a\"b", "a\nb", "-a", "<a>"] {
            assert!(!is_name(name), "{name}");
        }
        assert!(is_ours("Plumora-Pointer-12ab34") && !is_ours("Plum"));
    }

    #[test]
    fn two_forms_have_one_stem() {
        assert_eq!(["A-Dark", "A-dark", "A-Light", "A", "-Dark"].map(stem), ["A", "A", "A", "A", "-Dark"]);
        assert_eq!(Kind::Programs.form("Adwaita", true).as_deref(), Some("Adwaita-dark"));
        assert_eq!(Kind::Programs.form("Adwaita-dark", false).as_deref(), Some("Adwaita"));
        assert_eq!(Kind::Programs.form("plumora no such theme", false), None);
        assert_eq!(Kind::Icons.form("", false), None);
    }

    #[test]
    fn colors_are_found_behind_their_names() {
        let css = "@define-color bg #112233;\n@define-color theme_bg_color @bg;\n\
             @define-color theme_fg_color rgb(255, 0, 16);@define-color theme_selected_bg_color @a;\n\
             @define-color a @b;\n@define-color b @a;";
        assert_eq!(colors_in(css), Some([0x112233, 0x112233, 0xFF0010, 0xFF0010]));
        assert_eq!(colors_in("* { color: red; }"), None);
        assert_eq!(css_color("rgba(1,2,3,0.5)"), Some(0x010203));
        assert_eq!(css_color("shade(@a, 1.2)"), None);
        assert_eq!(imported("@import url(\"dark.css\");").as_deref(), Some("dark.css"));
        assert_eq!(imported("@import 'dark.css';").as_deref(), Some("dark.css"));
    }

    #[test]
    fn a_broken_pointer_is_no_picture() {
        let file = |size: u32, width: u32, at: u32| -> Vec<u8> {
            let mut file = b"Xcur".to_vec();
            let words = [16, 1, 1, 0xFFFD_0002, size, at, 36, 0xFFFD_0002, size, 1, width, 1, 0, 0, 0];
            file.extend(words.map(u32::to_le_bytes).concat());
            file.extend([0, 0, 128, 128]);
            file
        };
        let (width, height, pixels) = read_pointer(&file(48, 1, 28), 48).unwrap();
        assert_eq!((width, height, &pixels[..]), (1, 1, &[255, 0, 0, 128][..]));
        for broken in
            [file(48, 2, 28), file(48, 100_000, 28), file(48, 1, u32::MAX), b"Xcur".to_vec(), vec![]]
        {
            assert!(read_pointer(&broken, 48).is_none());
        }
    }

    #[test]
    fn a_theme_from_an_archive_is_there_afterwards() {
        let folder = std::env::temp_dir().join(format!("plumora-themes-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        let (new, share) = (folder.join("new"), folder.join("share"));
        let fill = |files: &[(&str, &str)]| {
            _ = fs::remove_dir_all(&new);
            for (name, text) in files {
                let place = new.join(name);
                fs::create_dir_all(place.parent().unwrap()).unwrap();
                fs::write(place, text).unwrap();
            }
        };
        let take = |archive: &str| take_in(&new, Path::new(archive), &share);
        fill(&[
            ("all/Fir/index.theme", INDEX),
            ("all/Fir/cursors/left_ptr", ""),
            ("all/Oak/gtk-3.0/gtk.css", ""),
            ("all/Plumora/gtk-3.0/gtk.css", ""),
            ("all/readme", ""),
        ]);
        let name = |name: &str| name.to_string();
        let wanted =
            [(Kind::Icons, name("Fir")), (Kind::Pointers, name("Fir")), (Kind::Programs, name("Oak"))];
        assert_eq!(take("/a.zip").unwrap(), wanted);
        assert!(share.join("icons/Fir/index.theme").is_file() && share.join("themes/Oak").is_dir());
        // Another one with this name takes its place, and one without a folder is called like the archive.
        fill(&[("gtk-3.20/gtk.css", "new")]);
        assert_eq!(take("/Oak.tar.xz").unwrap(), [(Kind::Programs, name("Oak"))]);
        assert!(share.join("themes/Oak/gtk-3.20/gtk.css").is_file());
        assert!(!share.join("themes/Oak/gtk-3.0").exists());
        assert_eq!(fs::read_dir(share.join("themes/Oak")).unwrap().count(), 1);
        fill(&[("a/readme", "")]);
        assert!(take("/a.zip").is_err());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn only_files_of_the_theme_are_read_and_only_small_ones() {
        let folder = std::env::temp_dir().join(format!("plumora-theme-css-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let css = folder.join("gtk.css");
        fs::write(&css, "@import \"/proc/self/pagemap\";\n@define-color theme_bg_color #112233;\n").unwrap();
        assert_eq!(colors(&css).map(|all| all[0]), Some(0x112233));
        // It says that it has no length, and has more than is wanted.
        let odd = Path::new("/proc/self/maps");
        assert_eq!((odd.metadata().unwrap().len(), small_file(odd, 10)), (0, None));
        assert_eq!(small_file(&css, 10), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
