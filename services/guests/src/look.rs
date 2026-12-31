//! How the desktop looks, in the words of others.

pub(crate) const INTERFACE: &str = "org.gnome.desktop.interface";
const ACCESS: &str = "org.gnome.desktop.a11y.interface";
const READERS: &str = "org.gnome.desktop.a11y.applications";
const WINDOWS: &str = "org.gnome.desktop.wm.preferences";

/// The accents that libadwaita knows. The first one is ours.
const ACCENTS: [(&str, &str); 7] = [
    ("purple", "purple"),
    ("blue", "blue"),
    ("teal", "teal"),
    ("green", "green"),
    ("orange", "orange"),
    ("pink", "pink"),
    ("gray", "slate"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub is_dark: bool,
    /// Its name in our settings, and the color itself: red, green and blue from 0 to 1.
    pub accent: (&'static str, [f64; 3]),
    /// Lines and letters stand out more.
    pub contrast: bool,
    pub is_still: bool,
    pub font: String,
    pub icons: String,
    /// Nothing for that of the system.
    pub pointer: Option<String>,
    pub pointer_size: i64,
    /// The buttons of titles: whether they are where lines begin, and whether one hides and one fills the screen.
    pub buttons: (bool, bool, bool),
}

/// A setting of GNOME: where it is, its name, and what it should be, as `gsettings` writes it.
pub(crate) type Wish = (&'static str, &'static str, String);

impl Look {
    pub(crate) fn wishes(&self) -> Vec<Wish> {
        let mut wishes = vec![
            (INTERFACE, "color-scheme", quoted(if self.is_dark { "prefer-dark" } else { "prefer-light" })),
            (INTERFACE, "gtk-theme", quoted(&self.theme())),
            (INTERFACE, "icon-theme", quoted(&self.icons)),
            (INTERFACE, "font-name", quoted(&format!("{} 10.5", self.font))),
            (INTERFACE, "enable-animations", (!self.is_still).to_string()),
            (INTERFACE, "cursor-size", self.pointer_size.to_string()),
            (ACCESS, "high-contrast", self.contrast.to_string()),
            (WINDOWS, "button-layout", quoted(&self.buttons())),
        ];
        if let Some((_, theirs)) = ACCENTS.iter().find(|(ours, _)| *ours == self.accent.0) {
            wishes.push((INTERFACE, "accent-color", quoted(theirs)));
        }
        if let Some(pointer) = &self.pointer {
            wishes.push((INTERFACE, "cursor-theme", quoted(pointer)));
        }
        wishes
    }

    /// Those of the start, a colon, and those of the end. GTK turns it around by itself where lines begin at the right.
    fn buttons(&self) -> String {
        let (at_start, hides, fills) = self.buttons;
        let all = [(hides, "minimize"), (fills, "maximize"), (true, "close")];
        let mut names: Vec<_> = all.into_iter().filter(|one| one.0).map(|one| one.1).collect();
        if at_start {
            names.reverse();
            return format!("{}:", names.join(","));
        }
        format!(":{}", names.join(","))
    }

    /// As package/themes.sh names them. GTK itself has the ones that stand out more.
    fn theme(&self) -> String {
        if self.contrast {
            return if self.is_dark { "HighContrastInverse" } else { "HighContrast" }.into();
        }
        let accent = if self.accent.0 == ACCENTS[0].0 { String::new() } else { format!("-{}", self.accent.0) };
        format!("Plumora{accent}{}", if self.is_dark { "-dark" } else { "" })
    }
}

/// With them all programs say what they show, and not only those that begin after the reader.
pub(crate) fn read_aloud() -> [Wish; 2] {
    let yes = || "true".to_string();
    [(INTERFACE, "toolkit-accessibility", yes()), (READERS, "screen-reader-enabled", yes())]
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Look, quoted};

    pub fn look() -> Look {
        Look {
            is_dark: true,
            accent: ("gray", [0.5, 0.25, 1.0]),
            contrast: false,
            is_still: false,
            font: "Noto Sans".into(),
            icons: "Plumora".into(),
            pointer: None,
            pointer_size: 24,
            buttons: (false, true, true),
        }
    }

    #[test]
    fn a_look_has_a_theme() {
        assert_eq!(look().theme(), "Plumora-gray-dark");
        assert_eq!(Look { is_dark: false, accent: ("purple", [0.0; 3]), ..look() }.theme(), "Plumora");
        assert_eq!(Look { contrast: true, ..look() }.theme(), "HighContrastInverse");
        let wishes = look().wishes();
        let of = |key: &str| wishes.iter().find(|wish| wish.1 == key).map(|wish| wish.2.as_str());
        assert_eq!((of("accent-color"), of("cursor-theme")), (Some("'slate'"), None));
        assert_eq!(of("font-name"), Some("'Noto Sans 10.5'"));
    }

    #[test]
    fn titles_have_the_same_buttons() {
        assert_eq!(look().buttons(), ":minimize,maximize,close");
        assert_eq!(Look { buttons: (true, false, true), ..look() }.buttons(), "close,maximize:");
    }

    #[test]
    fn a_name_cannot_end_its_quotes() {
        assert_eq!(quoted(r"a'b\"), r"'a\'b\\'");
    }
}
