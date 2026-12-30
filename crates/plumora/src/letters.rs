//! The letters: which families there are, what they look like, and how programs draw them.

use crate::folders;
use crate::look::CODE_FONT;
use crate::shell::{keep_in, run};
use crate::style::{HINTINGS, SMOOTHINGS, SUBPIXELS, Style, is_offered, is_part};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};

/// A family of letters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Family {
    pub name: String,
    /// Whether it has the letters of the person.
    pub fits: bool,
    /// Whether all its letters are equally wide.
    pub is_even: bool,
}

/// All families for people who write this language. Those that can write it come first.
pub fn families(code: &str, place: &str) -> Vec<Family> {
    let form = "%{family[0]}\t%{spacing}\t%{lang}\n";
    let text = crate::system::ask(&["fc-list", ":", "--format", form]).unwrap_or_default();
    read(&text, code, place)
}

fn read(text: &str, code: &str, place: &str) -> Vec<Family> {
    /// From here on the letters are equally wide, or those of Chinese are twice as wide.
    const EVEN: u32 = 90;
    let place = place.to_lowercase().replace('_', "-");
    let (mut all, mut parts): (BTreeMap<&str, Family>, HashSet<&str>) = Default::default();
    for line in text.lines() {
        let mut words = line.split('\t');
        let (Some(name), Some(spacing), Some(languages)) = (words.next(), words.next(), words.next()) else {
            continue;
        };
        let name = name.trim();
        let mut languages = languages.split('|');
        let (mut fits, mut is_latin) = (false, false);
        languages.by_ref().for_each(|language| {
            fits |= language == code || language == place;
            is_latin |= language == "en";
        });
        if is_part(name) && fits {
            parts.insert(name);
        } else if is_offered(name) && (is_latin || fits) {
            let family = all.entry(name).or_default();
            family.name = name.to_string();
            family.fits |= fits;
            family.is_even |= spacing.parse().is_ok_and(|spacing: u32| spacing >= EVEN);
        }
    }
    // What another one of the same family can write belongs to it.
    for family in all.values_mut() {
        family.fits |=
            parts.iter().any(|part| part.strip_prefix(&*family.name).is_some_and(|it| it.starts_with(' ')));
    }
    let mut all: Vec<Family> = all.into_values().collect();
    all.sort_by_key(|family| !family.fits);
    all
}

// ---- What they look like

/// A line written with a family: how large it is, and its points as RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
}

/// The lines that were drawn, by the names of the families. One that cannot be drawn has none.
pub type Samples = HashMap<String, Option<Sample>>;

/// Twice as large as on a usual screen, for those with small points.
const SCALE: u32 = 2;
const WIDE: u32 = 330 * SCALE;
const HIGH: u32 = 36 * SCALE;

/// Writes a text with each of these families, in white.
pub fn samples(families: &[(String, String)]) -> Vec<(String, Option<Sample>)> {
    let draw = |families: &[(String, String)]| {
        let mut program = Command::new("rsvg-convert");
        program.stderr(Stdio::null());
        let picture = crate::shell::convert(&mut program, sheet(families).as_bytes()).ok()?;
        crate::shell::decode_png(std::io::Cursor::new(picture), 64 << 20).ok()
    };
    let cut = |families: &[(String, String)]| -> Option<Vec<Sample>> {
        let (width, height, pixels) = draw(families)?;
        let is_whole = width == WIDE && height == HIGH * families.len() as u32;
        let row = (WIDE * HIGH * 4) as usize;
        is_whole.then(|| pixels.chunks_exact(row).map(narrow).collect())
    };
    if let Some(all) = cut(families) {
        return families.iter().zip(all).map(|((name, _), sample)| (name.clone(), Some(sample))).collect();
    }
    // One broken family has spoiled the sheet. Each alone, the others are there.
    let alone = |family: &(String, String)| {
        let sample = cut(std::slice::from_ref(family)).and_then(|mut all| all.pop());
        (family.0.clone(), sample)
    };
    families.iter().map(alone).collect()
}

/// A drawing with a line for each family. Their names have been looked at by `is_font`. Without the quotes a
/// name such as `Exo 2` would be none.
fn sheet(families: &[(String, String)]) -> String {
    let height = HIGH * families.len() as u32;
    let lines = families.iter().enumerate().map(|(index, (name, text))| {
        let text = text.replace('&', "&amp;").replace('<', "&lt;");
        // Each has its own window, so that the ends of high letters do not come into the next line.
        format!(
            "<svg x=\"0\" y=\"{}\" width=\"{WIDE}\" height=\"{HIGH}\"><text x=\"4\" y=\"{}\" \
             font-family=\"'{name}'\" font-size=\"{}\" fill=\"#fff\" xml:space=\"preserve\">{text}</text></svg>",
            HIGH * index as u32,
            HIGH * 68 / 100,
            16 * SCALE,
        )
    });
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDE}\" height=\"{height}\">{}</svg>",
        lines.collect::<String>()
    )
}

/// Without the empty part behind the line, which stands at the end of a row.
fn narrow(pixels: &[u8]) -> Sample {
    let line = (WIDE * 4) as usize;
    let last = |row: &[u8]| row.as_chunks::<4>().0.iter().rposition(|point| point[3] > 0);
    let width = pixels.chunks_exact(line).filter_map(last).max().map_or(1, |last| last + 1);
    let pixels = pixels.chunks_exact(line).flat_map(|row| &row[..width * 4]).copied().collect();
    Sample { size: (width as u32, HIGH), pixels }
}

impl Sample {
    /// Its size on the screen.
    pub fn size(&self) -> (f32, f32) {
        (self.size.0 as f32 / SCALE as f32, self.size.1 as f32 / SCALE as f32)
    }
}

// ---- How programs draw them

/// The programs of GTK hear of it at once, and with them those of Qt. All others ask fontconfig when they
/// start. The terminal has a file of its own.
pub fn tell(style: &Style) {
    let (smoothing, hinting) = (SMOOTHINGS[style.smoothing].0, HINTINGS[style.hinting].0);
    let order = SUBPIXELS[style.subpixels].0;
    for (key, value) in [
        ("document-font-name", format!("{} 11", style.font_document)),
        ("monospace-font-name", format!("{} 11", style.font_code)),
        ("font-antialiasing", smoothing.to_string()),
        ("font-hinting", hinting.to_string()),
        ("font-rgba-order", order.to_string()),
    ] {
        run(&["gsettings", "set", "org.gnome.desktop.interface", key, &value]);
    }
    let Some((settings, own)) = folders::config().zip(folders::in_home(".config/plumora")) else { return };
    let is_usual = (style.smoothing, style.hinting) == (1, 1);
    let rules = (!is_usual).then(|| rules(smoothing, hinting, order));
    keep_in(&settings.join("fontconfig/conf.d/80-plumora.conf"), rules.as_deref());
    let terminal = (style.font_code != CODE_FONT).then(|| terminal(&style.font_code, Path::new(TERMINAL)));
    keep_in(&own.join("programs/foot/foot.ini"), terminal.as_deref());
}

fn rules(smoothing: &str, hinting: &str, order: &str) -> String {
    let is_on = |on: bool| if on { "true" } else { "false" };
    let order = if smoothing == "rgba" { order } else { "none" };
    format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
         <!-- Written by the settings of Plumora. -->\n<fontconfig>\n  <match target=\"font\">\n    \
         <edit name=\"antialias\" mode=\"assign\"><bool>{}</bool></edit>\n    \
         <edit name=\"hinting\" mode=\"assign\"><bool>{}</bool></edit>\n    \
         <edit name=\"hintstyle\" mode=\"assign\"><const>hint{hinting}</const></edit>\n    \
         <edit name=\"rgba\" mode=\"assign\"><const>{order}</const></edit>\n  </match>\n</fontconfig>\n",
        is_on(smoothing != "none"),
        is_on(hinting != "none"),
    )
}

/// The settings of the terminal as they come with the desktop.
const TERMINAL: &str = "/etc/xdg/plumora/foot/foot.ini";

/// The same with another font before the usual ones, which have the letters that it lacks.
fn terminal(font: &str, usual: &Path) -> String {
    let before = std::fs::read_to_string(usual).unwrap_or_default();
    let fonts = before.lines().find_map(|line| line.trim().strip_prefix("font="));
    let fonts = fonts.map(|fonts| format!(", {}", fonts.trim())).unwrap_or_default();
    let include = if before.is_empty() { String::new() } else { format!("include={}\n", usual.display()) };
    format!("# Written by the settings of Plumora.\n{include}font={font}:size=11{fonts}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONTS: &str = "Noto Sans Thai\t\tth\nLoma\t\ten|th\nNoto Sans\t\tde|en|ru\nLoma\t\ten|th\nFira Code\t100\ten|ru\n\
         Noto Sans Mono\t\tde|en\nNoto Sans Mono\t100\tde|en\n.hidden\t\ten\n<odd>\t\ten\nPadauk\t\tmy\nZen\t\ten|zh-cn\nbroken\n";

    #[test]
    fn fonts_are_listed_once() {
        let names = |code: &str, place: &str| -> Vec<(String, bool)> {
            read(FONTS, code, place).into_iter().map(|family| (family.name, family.fits)).collect()
        };
        let all = |names: &[(&str, bool)]| -> Vec<(String, bool)> {
            names.iter().map(|(name, fits)| (name.to_string(), *fits)).collect()
        };
        // Beside Noto Sans, another one has the Thai letters.
        assert_eq!(
            names("th", "th_TH"),
            all(&[
                ("Loma", true),
                ("Noto Sans", true),
                ("Fira Code", false),
                ("Noto Sans Mono", false),
                ("Zen", false)
            ])
        );
        // One without Latin letters is there for those who can read it.
        assert_eq!(names("my", "my_MM")[0], ("Padauk".to_string(), true));
        assert_eq!(names("zh", "zh_CN")[0], ("Zen".to_string(), true));
        assert!(names("en", "en_US").iter().all(|(_, fits)| *fits));
        assert!(names("en", "en_US").iter().all(|(name, _)| name != "Padauk"));
        let even = read(FONTS, "en", "en_US").into_iter().filter(|family| family.is_even);
        assert_eq!(even.map(|family| family.name).collect::<Vec<_>>(), ["Fira Code", "Noto Sans Mono"]);
    }

    #[test]
    fn a_sample_is_as_wide_as_its_letters() {
        let mut pixels = vec![0; (WIDE * HIGH * 4) as usize];
        pixels[(WIDE * 4 + 40) as usize + 3] = 255;
        let sample = narrow(&pixels);
        assert_eq!((sample.size, sample.pixels.len()), ((11, HIGH), (11 * HIGH * 4) as usize));
        assert_eq!(narrow(&vec![0; (WIDE * HIGH * 4) as usize]).size, (1, HIGH));
        assert!(sheet(&[("Loma".to_string(), "a < b & c".to_string())]).contains("a &lt; b &amp; c"));
        assert!(sheet(&[("Exo 2".to_string(), String::new())]).contains("font-family=\"'Exo 2'\""));
    }

    #[test]
    fn programs_that_ask_fontconfig_draw_letters_the_same_way() {
        let text = rules("rgba", "full", "bgr");
        assert!(text.contains("<const>hintfull</const>") && text.contains("<const>bgr</const>"));
        let text = rules("none", "none", "bgr");
        assert!(text.contains("<const>none</const>") && !text.contains("true"));
    }

    #[test]
    fn the_terminal_keeps_the_usual_fonts_behind_the_new_one() {
        let file = std::env::temp_dir().join(format!("plumora-foot-{}.ini", std::process::id()));
        std::fs::write(&file, "# x\nfont=A:size=11, B:size=11\npad=1x1\n").unwrap();
        let text = terminal("Fira Code", &file);
        assert!(text.contains(&format!("include={}\n", file.display())));
        assert!(text.ends_with("font=Fira Code:size=11, A:size=11, B:size=11\n"));
        std::fs::remove_file(&file).unwrap();
        assert!(terminal("Fira Code", &file).ends_with("Plumora.\nfont=Fira Code:size=11\n"));
    }
}
