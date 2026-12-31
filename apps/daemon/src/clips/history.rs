//! What is kept, and for how long.

use std::sync::Arc;

use plumora_base::{clean_to, complain};
use plumora_link::{Clip, ClipWhat};
use plumora_surface::{Copied, Happened};

use super::shelf::{Shelf, size};

/// So much of a text is shown.
const SHOWN: usize = 300;
/// So many bytes of a text are looked at for that.
const SEEN: usize = 4096;
/// All pictures together have no more bytes.
const PICTURES: usize = 48 << 20;

pub struct History {
    /// The newest first.
    all: Vec<Kept>,
    most: usize,
    shelf: Shelf,
    /// The number of the last one there was.
    number: u32,
    /// What gets pasted now is the first of all.
    is_first: bool,
}

struct Kept {
    clip: Clip,
    /// Empty for a secret, and for a picture, which is on the shelf.
    text: Option<Arc<str>>,
    /// How many bytes a picture has.
    heavy: usize,
}

impl History {
    pub fn new(shelf: Shelf, most: usize) -> Self {
        Self { all: Vec::new(), most, shelf, number: 0, is_first: false }
    }

    pub fn is_wanted(&self) -> bool {
        self.most > 0
    }

    pub fn list(&self) -> Vec<Clip> {
        self.all.iter().map(|kept| kept.clip.clone()).collect()
    }

    /// Says whether anything is new.
    pub fn add(&mut self, happened: Happened, time: i64) -> bool {
        self.is_first = false;
        let number = self.number.wrapping_add(1);
        let (what, text, heavy) = match happened {
            Happened::Copied(Copied::Text(text)) => {
                if self.bring(|kept| kept.text.as_ref() == Some(&text), time) {
                    return true;
                }
                let shown = clean_to(&text[..text.floor_char_boundary(SEEN)], SHOWN);
                // Only blanks: nobody would know it again.
                if shown.is_empty() {
                    return false;
                }
                let long = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
                (ClipWhat::Text { start: shown, long }, Some(text), 0)
            }
            Happened::Copied(Copied::Picture(bytes)) => {
                let Some(size) = size(&bytes) else { return false };
                let is_same = |kept: &Kept| match &kept.clip.what {
                    ClipWhat::Picture { size: known, file } if (*known, kept.heavy) == (size, bytes.len()) => {
                        Shelf::read(file).as_ref() == Some(&bytes)
                    }
                    _ => false,
                };
                if self.bring(is_same, time) {
                    return true;
                }
                match self.shelf.put(number, &bytes) {
                    Ok(file) => (ClipWhat::Picture { size, file }, None, bytes.len()),
                    Err(error) => {
                        complain!("plumora-daemon: a picture that was copied is not kept: {error}");
                        return false;
                    }
                }
            }
            Happened::Secret => {
                // One line about them is enough.
                self.drop_all(|kept| kept.clip.what == ClipWhat::Secret);
                (ClipWhat::Secret, None, 0)
            }
            Happened::Other | Happened::Gone => return false,
        };
        self.is_first = what != ClipWhat::Secret;
        self.number = number;
        self.all.insert(0, Kept { clip: Clip { number, time, what }, text, heavy });
        self.trim();
        true
    }

    /// What gets pasted, if it is from here.
    pub fn last(&self) -> Option<Copied> {
        self.all.first().filter(|_| self.is_first).and_then(copied)
    }

    /// It is the newest then.
    pub fn take(&mut self, number: u32, time: i64) -> Option<Copied> {
        let found = copied(self.all.iter().find(|kept| kept.clip.number == number)?)?;
        self.bring(|kept| kept.clip.number == number, time);
        Some(found)
    }

    /// Says whether it is the one that gets pasted, and whether there was one.
    pub fn forget(&mut self, number: u32) -> (bool, bool) {
        let was_last = self.is_first && self.all.first().is_some_and(|kept| kept.clip.number == number);
        let before = self.all.len();
        self.drop_all(|kept| kept.clip.number == number);
        self.is_first &= !was_last;
        (was_last, self.all.len() < before)
    }

    pub fn forget_all(&mut self) {
        self.drop_all(|_| true);
        self.is_first = false;
    }

    /// Says whether that changes what is kept.
    pub fn set_most(&mut self, most: usize) -> bool {
        self.most = most;
        let before = self.all.len();
        self.trim();
        self.all.len() < before
    }

    /// Makes that one the first, if there is one.
    fn bring(&mut self, is_it: impl Fn(&Kept) -> bool, time: i64) -> bool {
        let Some(place) = self.all.iter().position(is_it) else { return false };
        let mut kept = self.all.remove(place);
        kept.clip.time = time;
        self.all.insert(0, kept);
        self.is_first = true;
        true
    }

    fn trim(&mut self) {
        let (mut heavy, mut left) = (0, self.most);
        let shelf = &self.shelf;
        self.all.retain(|kept| {
            heavy += kept.heavy;
            // One picture that is too heavy for all others does not take the lighter ones along.
            let stays = left > 0 && heavy <= PICTURES;
            if stays {
                left -= 1;
            } else {
                heavy -= kept.heavy;
                shelf.drop(kept.clip.number);
            }
            stays
        });
        self.is_first &= !self.all.is_empty();
    }

    fn drop_all(&mut self, is_it: impl Fn(&Kept) -> bool) {
        let shelf = &self.shelf;
        self.all.retain(|kept| {
            let goes = is_it(kept);
            if goes {
                shelf.drop(kept.clip.number);
            }
            !goes
        });
    }
}

fn copied(kept: &Kept) -> Option<Copied> {
    match &kept.clip.what {
        ClipWhat::Text { .. } => kept.text.clone().map(Copied::Text),
        ClipWhat::Picture { file, .. } => Shelf::read(file).map(Copied::Picture),
        ClipWhat::Secret => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use plumora_link::ClipWhat;
    use plumora_surface::{Copied, Happened};

    use super::{History, Shelf};

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("plumora-clips-{name}-{}", std::process::id()))
    }

    fn text(text: &str) -> Happened {
        Happened::Copied(Copied::Text(text.into()))
    }

    fn picture(side: u32, heavy: usize) -> Happened {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend([side.to_be_bytes(), side.to_be_bytes()].concat());
        bytes.resize(heavy, 7);
        Happened::Copied(Copied::Picture(bytes.into()))
    }

    fn starts(history: &History) -> Vec<String> {
        let start = |what| match what {
            ClipWhat::Text { start, .. } => start,
            ClipWhat::Picture { size, .. } => size.0.to_string(),
            ClipWhat::Secret => "secret".to_string(),
        };
        history.list().into_iter().map(|clip| start(clip.what)).collect()
    }

    #[test]
    fn the_newest_is_first_and_nothing_is_there_twice() {
        let mut history = History::new(Shelf::new(folder("twice")), 3);
        for (time, word) in ["a", "b", "a", "  c \n d ", "\n "].into_iter().enumerate() {
            history.add(text(word), time as i64);
        }
        assert_eq!(starts(&history), ["c d", "a", "b"]);
        history.add(text("e"), 9);
        assert_eq!(starts(&history), ["e", "c d", "a"], "no more than three");
        assert!(history.set_most(1) && !history.set_most(5));
        assert_eq!(starts(&history), ["e"]);
        history.set_most(0);
        assert!(!history.is_wanted() && history.list().is_empty() && history.last().is_none());
    }

    #[test]
    fn a_secret_is_only_mentioned() {
        let mut history = History::new(Shelf::new(folder("secret")), 5);
        history.add(text("a"), 0);
        history.add(Happened::Secret, 1);
        history.add(Happened::Secret, 2);
        assert_eq!(starts(&history), ["secret", "a"]);
        assert_eq!(history.last(), None, "it must not come back when its program clears it");
        let number = history.list()[0].number;
        assert_eq!(history.take(number, 3), None);
    }

    #[test]
    fn what_is_taken_or_was_last_can_be_pasted_when_its_program_has_ended() {
        let mut history = History::new(Shelf::new(folder("last")), 5);
        history.add(text("a"), 0);
        history.add(text("b"), 1);
        assert_eq!(history.last(), Some(Copied::Text("b".into())));
        let first = history.list()[1].number;
        assert_eq!(history.take(first, 2), Some(Copied::Text("a".into())));
        assert_eq!((starts(&history), history.last()), (vec!["a".into(), "b".into()], Some(Copied::Text("a".into()))));
        assert_eq!(history.forget(first), (true, true));
        assert_eq!((history.last(), history.forget(first)), (None, (false, false)));
        // A file, which is not kept: then the text before it must not take its place.
        history.add(text("b"), 3);
        history.add(Happened::Other, 4);
        assert_eq!(history.last(), None);
    }

    #[test]
    fn pictures_go_with_their_line() {
        let folder = folder("pictures");
        let mut history = History::new(Shelf::new(folder.clone()), 5);
        let files = || std::fs::read_dir(&folder).unwrap().count();
        history.add(picture(3, 100), 0);
        history.add(picture(4, 100), 1);
        history.add(picture(3, 100), 2);
        assert_eq!((starts(&history), files()), (vec!["3".to_string(), "4".into()], 2));
        assert_eq!(history.last().map(Happened::Copied), Some(picture(3, 100)));
        for side in 10..14 {
            history.add(picture(side, 16 << 20), 3);
        }
        assert_eq!((starts(&history), files()), (vec!["13".to_string(), "12".into(), "11".into()], 3));
        history.forget_all();
        assert_eq!(files(), 0);
        std::fs::remove_dir(&folder).unwrap();
    }
}
