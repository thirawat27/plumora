//! The look "Float + Solid Minimal": solid surfaces that float, neutral colors, one accent.

use crate::style::{Style, to_hex, write_color};
use crate::themes::Kind;
use alovira::prelude::*;
use undora_shared::files::{text_of, write_whole};

pub const CODE_FONT: &str = "Noto Sans Mono";

/// What the bar and all panels are made of.
pub fn ground(dark: bool) -> Color {
    Color::hex(if dark { 0x42434E } else { 0xFBFBFC })
}

/// Gives the programs of GTK the accent at once.
pub fn tell_accent(style: &Style, dark: bool) {
    let theme = write_accent(style, dark).unwrap_or_else(|error| {
        eprintln!("the programs keep their accent: {error}");
        base_theme(dark).to_string()
    });
    let theme = Kind::Programs.form(&style.program_theme, dark).unwrap_or(theme);
    crate::apps::start(&["gsettings", "set", SETTINGS, "gtk-theme", &theme].map(str::to_string));
}

const OURS: [&str; 2] = ["/* The accent of Plumora */", "/* End of the accent of Plumora */"];

fn base_theme(dark: bool) -> &'static str {
    if dark { "Plumora-Dark" } else { "Plumora" }
}

/// The programs of GTK 3 get a theme of their own, which is ours in another color. Its name has the
/// color, because they only read a theme again when its name changes. Those of GTK 4 have a file for
/// what the person wants to look different, and read it when they start. The name of the theme.
fn write_accent(style: &Style, dark: bool) -> std::io::Result<String> {
    let base = base_theme(dark);
    let Some(home) = std::env::var_os("HOME") else { return Ok(base.to_string()) };
    let home = std::path::Path::new(&home);
    let is_usual = style.accent == Style::default().accent;
    let hex = |color: Color| write_color(to_hex(color));
    let accent = style.accent(dark);

    let file = home.join(".config/gtk-4.0/gtk.css");
    match text_of(&file) {
        Ok(there) => {
            let new = with_ours(&there, &lines_of_gtk4(style, dark, crate::system::is_whole()));
            if new != there {
                std::fs::create_dir_all(home.join(".config/gtk-4.0"))?;
                write_whole(&file, new.as_bytes())?;
            }
        }
        Err(error) => eprintln!("{} stays as it is: {error}", file.display()),
    }

    let themes = home.join(".local/share/themes");
    let code = &write_color(style.accent)[1..];
    let theme = match (is_usual, dark) {
        (true, _) => base.to_string(),
        (false, true) => format!("Plumora-{code}-Dark"),
        (false, false) => format!("Plumora-{code}"),
    };
    if !is_usual {
        let old = format!(
            "@import url(\"/usr/share/themes/{base}/gtk-3.0/gtk.css\");\n@define-color accent {color};\n\
             @define-color tint {};\n@define-color on_accent {};\n",
            hex(style.tint(dark)),
            hex(accent.contrasting()),
            color = hex(accent),
        );
        std::fs::create_dir_all(themes.join(&theme).join("gtk-3.0"))?;
        write_whole(&themes.join(&theme).join("gtk-3.0/gtk.css"), old.as_bytes())?;
    }
    crate::style::forget_others(&themes, "Plumora", &theme)?;
    Ok(theme)
}

/// The accent for the programs of GTK 4. Every desktop reads their file, so on another Debian, where
/// there can be more than ours, they keep the usual one.
fn lines_of_gtk4(style: &Style, dark: bool, whole: bool) -> String {
    if !whole || style.accent == Style::default().accent {
        return String::new();
    }
    let hex = |color: Color| write_color(to_hex(color));
    // White text lies on this one, also where the light is dark.
    let ground = style.accent(false);
    format!(
        ":root {{ --accent-bg-color: {}; --accent-fg-color: {}; --accent-color: {}; }}",
        hex(ground),
        hex(ground.contrasting()),
        hex(style.accent(dark))
    )
}

/// For the icons of Xfce. Their names fit our wallpaper by themselves. On anything else they are written
/// in white or in dark, whatever can be read there. The program that draws them has to start again for
/// it, and does so by itself.
pub fn tell_old_icons(ink: Option<bool>) {
    let Some(home) = std::env::var_os("HOME") else { return };
    let folder = std::path::Path::new(&home).join(".config/gtk-3.0");
    let file = folder.join("gtk.css");
    let there = match text_of(&file) {
        Ok(there) => there,
        Err(error) => return eprintln!("{} stays as it is: {error}", file.display()),
    };
    let ours = ink.map(|white| {
        let (ink, edge) = if white { ("#ffffff", "#000000") } else { ("#26272c", "#ffffff") };
        format!(
            "XfdesktopIconView.view .label:not(:selected):not(:active) {{ color: {ink}; \
             text-shadow: 0 0 3px alpha({edge}, 0.8); }}"
        )
    });
    let new = with_ours(&there, &ours.unwrap_or_default());
    if new == there {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(folder).and_then(|()| write_whole(&file, new.as_bytes())) {
        return eprintln!("the names of the icons keep their color: {error}");
    }
    crate::shell::run(&["pkill", "-x", "xfdesktop"]);
}

/// A file with our lines at its end, in the place of those of the last time. If somebody has deleted
/// the line that ends them, nobody knows which lines are ours: all stay.
fn with_ours(text: &str, ours: &str) -> String {
    let own = text.split_once(OURS[0]).map_or(text.to_string(), |(before, rest)| {
        let after = rest.split_once(OURS[1]).map_or(rest, |(_, after)| after);
        format!("{before}{}", after.trim_start_matches('\n'))
    });
    if ours.is_empty() {
        return own;
    }
    let gap = if own.is_empty() || own.ends_with('\n') { "" } else { "\n" };
    format!("{own}{gap}{}\n{ours}\n{}\n", OURS[0], OURS[1])
}

/// The font with the pictures of the emoji. All distributions have it.
pub const EMOJI: &str = "Noto Color Emoji";

pub fn theme(dark: bool, style: &Style) -> Theme {
    let mut theme = if dark { Theme::dark() } else { Theme::default() };
    let mut surface = {
        // Frosted glass is drawn on a solid ground.
        let solid = if style.frosted { 1.0 } else { style.solid as f32 / 100.0 };
        Finish::plain(ground(false).fade(solid), ground(true).fade(solid))
    };
    surface.bevel = 0.0;
    theme = theme.made_of(surface);
    // The whole shadow falls within the margin of the view; the screen would cut off more.
    (theme.thick.shadow, theme.thick.shadow_radius) = (0.22, 4.0);
    (theme.thick.shadow_offset, theme.thick.shadow_tint) = (1.5, 0.0);
    theme.accent = style.accent(dark);
    theme.font = Some(style.font.clone());
    theme.mono_font = Some(style.font_code.clone());
    // Else an old font such as DejaVu Sans draws many emoji, in black and white. The first one has arrows and other
    // signs, which are no pictures.
    theme.fallback_fonts = ["Noto Sans Math", EMOJI].map(str::to_string).to_vec();
    theme.motion_bounce = [0.0, 0.4, 1.0][style.movement];
    theme.motion_speed = style.movement_speed as f32 / 100.0;
    theme
}

/// Behind the overview, and its cards.
pub fn overview(dark: bool) -> (Color, Color) {
    let [ground, card] = if dark { [0x2B2C35, 0x42434E] } else { [0xE9E6F6, 0xFBFBFC] };
    (Color::hex(ground), Color::hex(card))
}

const SETTINGS: &str = "org.gnome.desktop.interface";

/// Whether the person wants dark programs. The programs of Debian ask the same setting.
pub fn is_dark() -> bool {
    let output = std::process::Command::new("gsettings").args(["get", SETTINGS, "color-scheme"]).output();
    output.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("dark"))
}

/// Makes the programs of GTK, and those that ask the portal, light or dark at once.
pub fn tell_programs(dark: bool, style: &Style) {
    let scheme = if dark { "prefer-dark" } else { "prefer-light" };
    crate::apps::start(&["gsettings", "set", SETTINGS, "color-scheme", scheme].map(str::to_string));
    tell_icons(dark, style);
    tell_accent(style, dark);
    // Messages have no look that changes by itself.
    if crate::notices::is_old() {
        crate::apps::start(&["sh", "-c", "sleep 1; exec plumora-notify"].map(str::to_string));
    }
    if let Err(error) = write_frames(style, dark) {
        eprintln!("the frames of the windows keep their look: {error}");
    }
    crate::apps::start(&["labwc", "--reconfigure"].map(str::to_string));
}

/// Gives the programs and our own views the icons that the person has chosen.
pub fn tell_icons(dark: bool, style: &Style) {
    let own = Kind::Icons.form(&style.icon_theme, dark);
    crate::themes::use_icons(own.as_deref());
    let theme = own.as_deref().unwrap_or(base_theme(dark));
    crate::apps::start(&["gsettings", "set", SETTINGS, "icon-theme", theme].map(str::to_string));
}

/// A program can change the light alone, without the theme. Then dark names of icons lie on a dark
/// wallpaper. A theme that is not ours is a choice of the person.
pub fn keep_together(dark: bool, style: &Style) {
    let output = std::process::Command::new("gsettings").args(["get", SETTINGS, "gtk-theme"]).output();
    let Ok(output) = output else { return };
    if is_apart(&String::from_utf8_lossy(&output.stdout), dark) {
        tell_programs(dark, style);
    }
}

fn is_apart(theme: &str, dark: bool) -> bool {
    let theme = theme.trim().trim_matches('\'');
    theme.starts_with("Plumora") && theme.ends_with("-Dark") != dark
}

const MADE: &str = "# Made by the settings of Plumora";

/// The frames of the windows follow through two places in which labwc looks before the theme of
/// the system: one for the colors, one for the drawings of the buttons. What the person put there
/// stays.
pub fn write_frames(style: &Style, dark: bool) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME") else { return Ok(()) };
    let home = std::path::Path::new(&home);
    let theme = std::path::Path::new("/usr/share/themes/Plumora-Dark/openbox-3");
    let mut text = String::new();
    if dark {
        text = std::fs::read_to_string(theme.join("themerc"))?;
    }
    let accent = write_color(to_hex(style.accent(dark)));
    if style.accent != Style::default().accent {
        let back = write_color(to_hex(style.tint(dark)));
        for part in ["item.active.border", "preview.border"] {
            let osd = if part.starts_with("item") { "style-thumbnail." } else { "" };
            text += &format!("osd.window-switcher.{osd}{part}.color: {accent}\n");
        }
        text += &format!("osd.window-switcher.style-thumbnail.item.active.bg.color: {back}\n");
        text += &format!("magnifier.border.color: {accent}\n");
    }
    if style.frame > 0 {
        text += &format!("border.width: {}\nwindow.active.border.color: {accent}\n", style.frame);
    }
    let place = home.join(".config/labwc/themerc-override");
    set_frames(&place, &text)?;
    link(dark, theme, &home.join(".local/share/themes/Plumora/openbox-3"))
}

/// An empty file is ours too: a full disk has left it.
fn set_frames(place: &std::path::Path, text: &str) -> std::io::Result<()> {
    let there = std::fs::read_to_string(place);
    let is_ours = there.is_ok_and(|there| there.is_empty() || there.starts_with(MADE));
    if !text.is_empty() && (is_ours || !place.exists()) {
        std::fs::create_dir_all(place.parent().unwrap())?;
        write_whole(place, format!("{MADE}\n{text}").as_bytes())?;
    } else if is_ours {
        std::fs::remove_file(place)?;
    }
    Ok(())
}

/// Puts the link there or takes it away; anything else in its place is not ours.
fn link(wanted: bool, target: &std::path::Path, place: &std::path::Path) -> std::io::Result<()> {
    if std::fs::read_link(place).is_ok_and(|there| there == target) {
        std::fs::remove_file(place)?;
    }
    if wanted {
        std::fs::create_dir_all(place.parent().unwrap())?;
        std::os::unix::fs::symlink(target, place)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_the_person_is_not_lost() {
        let own = "window { color: red; }";
        let first = with_ours(own, "a");
        assert!(first.starts_with("window { color: red; }\n/* The accent"));
        assert_eq!(with_ours(&first, "b"), first.replace("\na\n", "\nb\n"));
        assert_eq!(with_ours(&first, "").trim_end(), own);
        assert_eq!(with_ours("", ""), "");
        assert_eq!(with_ours(&format!("{}\na\nmine\n", OURS[0]), ""), "a\nmine\n");
    }

    #[test]
    fn frames_that_a_full_disk_left_empty_come_back() {
        let folder = std::env::temp_dir().join(format!("undora-frames-{}", std::process::id()));
        let file = folder.join("labwc/themerc-override");
        let there = || std::fs::read_to_string(&file).unwrap();
        set_frames(&file, "border.width: 2\n").unwrap();
        assert_eq!(there(), format!("{MADE}\nborder.width: 2\n"));
        std::fs::write(&file, "").unwrap();
        set_frames(&file, "border.width: 3\n").unwrap();
        assert_eq!(there(), format!("{MADE}\nborder.width: 3\n"));
        set_frames(&file, "").unwrap();
        assert!(!file.exists());
        // What the person wrote stays.
        std::fs::write(&file, "border.width: 9\n").unwrap();
        set_frames(&file, "border.width: 3\n").unwrap();
        set_frames(&file, "").unwrap();
        assert_eq!(there(), "border.width: 9\n");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn other_desktops_keep_their_accent() {
        let style = Style { accent: 0x0f8a8a, ..Style::default() };
        assert!(lines_of_gtk4(&style, true, true).contains("--accent-bg-color"));
        assert_eq!(lines_of_gtk4(&style, true, false), "");
        assert_eq!(lines_of_gtk4(&Style::default(), false, true), "");
    }

    #[test]
    fn only_our_theme_follows_the_light() {
        assert!(is_apart("'Plumora'\n", true) && is_apart("'Plumora-0f8a8a-Dark'\n", false));
        assert!(!is_apart("'Plumora'\n", false) && !is_apart("'Plumora-Dark'\n", true));
        assert!(!is_apart("'Adwaita'\n", true));
    }
}
