//! What was asked, and what comes of each word of the checker.

use plumora_base::forget;

use crate::checker::Word;
use crate::finger;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub text: String,
    pub is_secret: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    /// Somebody can type.
    #[default]
    Asks,
    /// What was typed is looked at.
    Checks,
    Wrong,
    /// PAM has said yes without a question: this person has no password. The next key is enough.
    Open,
    /// PAM cannot say it, for this reason.
    Broken(String),
}

/// What has to be done after a word of the checker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// The answer that was given before the question.
    Answer,
    Again,
    Unlock,
}

#[derive(Default)]
pub struct Asked {
    pub stand: Stand,
    pub prompt: Option<Prompt>,
    /// What is typed now.
    pub typed: String,
    /// Such as what a reader of fingers wants.
    pub told: String,
    /// What the reader waits for, where there is one.
    pub finger: Option<finger::Stand>,
    /// A security key waits until somebody touches it.
    pub has_key: bool,
    /// The answer was given before PAM has asked for it, such as while it waits for a finger.
    pub is_given: bool,
}

impl Asked {
    /// Another checker begins.
    pub fn begin(&mut self) {
        (self.prompt, self.is_given) = (None, false);
        self.told.clear();
    }

    pub fn hear(&mut self, word: Word) -> Next {
        match word {
            Word::Asks { text, is_secret } => {
                self.prompt = Some(Prompt { text: text.trim_end_matches([':', ' ']).to_string(), is_secret });
                if std::mem::take(&mut self.is_given) {
                    return Next::Answer;
                }
                if self.stand == Stand::Checks {
                    self.stand = Stand::Asks;
                }
                Next::Nothing
            }
            Word::Tells(text) | Word::Fails(text) => {
                self.told = text;
                Next::Nothing
            }
            Word::Is(true) if self.prompt.is_none() && self.told.is_empty() => {
                self.stand = Stand::Open;
                Next::Nothing
            }
            Word::Is(true) => Next::Unlock,
            Word::Is(false) => {
                // One that refuses without a question would do so for ever.
                let has_asked = self.prompt.take().is_some();
                // A finger that did not come is nothing wrong.
                let is_wrong = has_asked || self.is_given;
                (self.stand, self.is_given) = (if is_wrong { Stand::Wrong } else { Stand::Asks }, false);
                if has_asked { Next::Again } else { Next::Nothing }
            }
            Word::Broken(why) => {
                (self.stand, self.prompt, self.is_given) = (Stand::Broken(why), None, false);
                Next::Nothing
            }
        }
    }

    pub fn is_checked(&self) -> bool {
        self.stand == Stand::Checks
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        forget(std::mem::take(&mut self.typed));
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Next, Stand};
    use crate::checker::Word;

    fn asks(text: &str) -> Word {
        Word::Asks { text: text.into(), is_secret: true }
    }

    #[test]
    fn a_wrong_password_is_asked_for_again() {
        let mut asked = Asked::default();
        assert_eq!(asked.hear(asks("Password: ")), Next::Nothing);
        assert_eq!(asked.prompt.as_ref().unwrap().text, "Password");
        asked.stand = Stand::Checks;
        assert_eq!((asked.hear(Word::Is(false)), &asked.stand), (Next::Again, &Stand::Wrong));
        asked.begin();
        assert_eq!((asked.hear(asks("Password:")), &asked.stand), (Next::Nothing, &Stand::Wrong), "it still says why");
        assert_eq!(asked.hear(Word::Is(true)), Next::Unlock);
    }

    #[test]
    fn the_second_question_waits_for_another_answer() {
        let mut asked = Asked::default();
        asked.hear(asks("Password:"));
        asked.stand = Stand::Checks;
        assert_eq!((asked.hear(asks("Code:")), &asked.stand), (Next::Nothing, &Stand::Asks));
    }

    #[test]
    fn a_password_counts_that_was_typed_while_a_finger_was_wanted() {
        let mut asked = Asked::default();
        asked.hear(Word::Tells("Place your finger on the reader".into()));
        (asked.stand, asked.is_given) = (Stand::Checks, true);
        assert_eq!(asked.hear(asks("Password:")), Next::Answer);
        assert!(asked.is_checked() && !asked.is_given);
        asked.begin();
        asked.hear(Word::Tells("Place your finger on the reader".into()));
        assert_eq!(asked.hear(Word::Is(true)), Next::Unlock, "the finger was right");
    }

    #[test]
    fn who_has_no_password_opens_it_by_hand() {
        let mut asked = Asked::default();
        assert_eq!((asked.hear(Word::Is(true)), &asked.stand), (Next::Nothing, &Stand::Open));
    }

    #[test]
    fn a_no_without_a_question_does_not_go_round() {
        let mut asked = Asked::default();
        assert_eq!((asked.hear(Word::Is(false)), &asked.stand), (Next::Nothing, &Stand::Asks));
        assert_eq!(asked.hear(Word::Broken("no".into())), Next::Nothing);
        assert_eq!(asked.stand, Stand::Broken("no".into()));
    }
}
