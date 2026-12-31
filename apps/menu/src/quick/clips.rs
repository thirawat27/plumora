//! What has been copied.

use plumora_look::link::{Clip, ClipWhat};
use plumora_look::words::{Words, to_say};
use plumora_look::{Picture, picture};
use plumora_search::{Field, Query};

use super::view::{Row, Sign};

const TEXT: Picture = picture!("icons", "file-text");
/// Not worth a word.
const BLANKS: usize = 20;
const SECRET: Picture = picture!("icons", "password");

pub fn rows(clips: &[Clip], text: &str, words: &Words) -> Vec<Row> {
    let query = Query::new(text);
    let all = clips.iter().map(|clip| row(clip, words));
    // They stay in their order: the last one is mostly the one.
    all.filter(|row| query.is_empty() || query.rank(&[Field::new(&row.title, 100)]).is_some()).collect()
}

fn row(clip: &Clip, words: &Words) -> Row {
    let (title, about, sign, can) = match &clip.what {
        ClipWhat::Text { start, long } => {
            // Blanks at its end do not count as more.
            let about = if (*long as usize) > start.chars().count() + BLANKS {
                words.say(to_say("{} letters")).replace("{}", &long.to_string())
            } else {
                String::new()
            };
            (start.clone(), about, Sign::Picture(TEXT), true)
        }
        ClipWhat::Picture { size: (wide, high), file } => {
            let title = words.say(to_say("Picture")).to_string();
            (title, format!("{wide} × {high}"), Sign::File(file.display().to_string()), true)
        }
        ClipWhat::Secret => {
            let title = words.say(to_say("A password")).to_string();
            (
                title,
                words.say(to_say("It is not kept, so that nobody finds it here")).into(),
                Sign::Picture(SECRET),
                false,
            )
        }
    };
    Row { number: clip.number, title, about, sign, can }
}

#[cfg(test)]
mod tests {
    use plumora_look::link::{Clip, ClipWhat};
    use plumora_look::words::{Language, Words};

    use super::rows;

    #[test]
    fn a_text_finds_what_was_copied() {
        let clip = |number, what| Clip { number, time: 0, what };
        let text = |start: &str, long| ClipWhat::Text { start: start.into(), long };
        let clips = [
            clip(3, ClipWhat::Secret),
            clip(2, ClipWhat::Picture { size: (8, 6), file: "/run/2.png".into() }),
            clip(1, text("the train at nine", 900)),
        ];
        let words = Words::of(Language::from_locale("C"));
        let of = |text| {
            rows(&clips, text, &words).into_iter().map(|row| (row.number, row.about, row.can)).collect::<Vec<_>>()
        };
        assert_eq!(of("train"), [(1, "900 letters".to_string(), true)]);
        assert_eq!(of("").iter().map(|row| (row.0, row.2)).collect::<Vec<_>>(), [(3, false), (2, true), (1, true)]);
        assert_eq!(of("")[1].1, "8 × 6");
    }
}
