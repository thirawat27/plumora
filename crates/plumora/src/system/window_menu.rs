//! The menu of a window in the language of the person: labwc reads its texts from a file, and its own ones
//! are not there in every language. What makes no sense for a window, labwc leaves out by itself.

use super::frames::escaped;
use super::{home, run};
use crate::words::{Language, Word};
use undora_shared::files::{text_of, write_whole};

const OURS: &str = "<!-- Written by the settings of Plumora; delete this line to keep your own. -->";

enum Part {
    /// A word, its drawing, and what labwc does.
    Item(Word, &'static str, &'static str),
    /// The workspaces, which labwc lists.
    Spaces,
    Line,
}
use Part::{Item, Line, Spaces};

static PARTS: [Part; 13] = [
    Item(Word::PutAway, "hide", "Iconify"),
    Item(Word::FillScreen, "fill", "ToggleMaximize"),
    Item(Word::RollUp, "roll", "ToggleShade"),
    Line,
    Item(Word::MoveWindow, "move", "Move"),
    Item(Word::ResizeWindow, "size", "Resize"),
    Line,
    Item(Word::OnTop, "top", "ToggleAlwaysOnTop"),
    Item(Word::OnEverySpace, "everywhere", "ToggleOmnipresent"),
    Spaces,
    Item(Word::ToOtherScreen, "screen", "ToNextScreen"),
    Line,
    Item(Word::Close, "close", "Close"),
];

fn text(language: &Language) -> String {
    let named = |word: Word, drawing: &str| {
        // One line below a letter would choose it by a key.
        let word = escaped(&language.say(word).replace('_', "__"));
        format!("label=\"{word}\" icon=\"/usr/share/plumora/icons/window-{drawing}.svg\"")
    };
    let part = |part: &Part| match part {
        Item(word, drawing, action) => {
            format!("    <item {}><action name=\"{action}\"/></item>\n", named(*word, drawing))
        }
        Spaces => {
            format!("    <menu id=\"client-send-to-menu\" {}/>\n", named(Word::ToOtherSpace, "space"))
        }
        Line => "    <separator/>\n".to_string(),
    };
    let parts: String = PARTS.iter().map(part).collect();
    format!(
        "<?xml version=\"1.0\"?>\n{OURS}\n<openbox_menu>\n  <menu id=\"client-menu\">\n{parts}  </menu>\n</openbox_menu>\n"
    )
}

/// Writes it, and lets the compositor read it if it was another one. A file of the person stays.
pub fn write(language: &Language) {
    let Some(folder) = home(".config/labwc") else { return };
    let file = folder.join("menu.xml");
    let new = text(language);
    let written = text_of(&file).and_then(|there| {
        if there == new || !(there.is_empty() || there.contains(OURS)) {
            return Ok(false);
        }
        std::fs::create_dir_all(&folder)?;
        write_whole(&file, new.as_bytes())?;
        Ok(true)
    });
    match written {
        Ok(true) => run(&["labwc", "--reconfigure"]),
        Ok(false) => {}
        Err(error) => eprintln!("the menu of the windows keeps its words: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::LANGUAGES;

    #[test]
    fn the_menu_speaks_every_language() {
        for index in 0..LANGUAGES.len() {
            let language = Language::new(index);
            let text = text(&language);
            for word in [Word::RollUp, Word::ToOtherSpace, Word::Close] {
                assert!(text.contains(&format!("label=\"{}\"", language.say(word))), "{index} {word:?}");
            }
            assert_eq!(text.matches("<action ").count(), 9);
        }
    }

    #[test]
    fn every_entry_has_its_drawing() {
        macro_rules! drawings {
            ($($name:literal)*) => {
                [$(($name, include_str!(concat!("../../../../assets/icons/window-", $name, ".svg")))),*]
            };
        }
        let there = drawings!("hide" "fill" "roll" "move" "size" "top" "everywhere" "space" "screen" "close");
        assert!(there.iter().all(|(_, drawing)| drawing.starts_with("<svg")));
        let wanted = PARTS.iter().filter_map(|part| match part {
            Item(_, drawing, _) => Some(*drawing),
            Spaces => Some("space"),
            Line => None,
        });
        assert_eq!(wanted.collect::<Vec<_>>(), there.map(|(name, _)| name));
    }
}
