//! The picture of a program. Until the list of installed programs exists, only some are known.

use plumora_look::{Picture, picture};

const KNOWN: [(&[&str], Picture); 6] = [
    (&["terminal", "foot", "xterm", "konsole", "kitty", "alacritty"], picture!("icons", "terminal")),
    (&["firefox", "chrom", "browser", "epiphany"], picture!("icons", "browser")),
    (&["mousepad", "gedit", "texteditor", "kate"], picture!("icons", "editor")),
    (&["thunar", "nautilus", "dolphin", "nemo"], picture!("icons", "files")),
    (&["calculator"], picture!("icons", "calculator")),
    (&["mpv", "vlc"], picture!("icons", "media")),
];
const OTHER: Picture = picture!("icons", "program");

pub fn picture_of(program: &str) -> Picture {
    let program = program.to_lowercase();
    let is_it = |(names, _): &&(&[&str], Picture)| names.iter().any(|name| program.contains(name));
    KNOWN.iter().find(is_it).map_or(OTHER, |(_, picture)| *picture)
}

#[cfg(test)]
mod tests {
    use super::picture_of;

    #[test]
    fn a_program_is_known_by_a_part_of_its_name() {
        assert_eq!(picture_of("org.mozilla.Firefox").name, "browser");
        assert_eq!(picture_of("XTerm").name, "terminal");
        assert_eq!(picture_of("something").name, "program");
        assert_eq!(picture_of("").name, "program");
    }
}
