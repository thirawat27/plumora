//! The files with translations: they follow the texts in the code, which has the English ones.

use crate::package::project;
use undora_words::source::Set;

const WORDS: Set = Set {
    sources: &["crates/undora-desktop/src/words.rs", "crates/undora-shared/src/words.rs"],
    folder: "files/usr/share/undora/words",
    template: "crates/undora-words/new-language.po",
};

pub fn update() -> Result<(), String> {
    WORDS.update(&project())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_follow_the_code() {
        let (old, texts) = WORDS.old(&project()).unwrap();
        assert!(texts > 300, "{texts}");
        assert!(old.is_empty(), "run `cargo plumora words` for {old:?}");
    }
}
