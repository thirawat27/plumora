//! One question: whose password is asked for, and how far that is.

use plumora_base::complain;
use plumora_base::forget;

use crate::helper::{Helper, Word};
use crate::request::Request;
use crate::users::User;

pub struct Asked {
    pub request: Request,
    /// The place of the chosen one in the request.
    pub user: usize,
    /// Of the helper that is heard now. An older one may still say something.
    pub number: u32,
    pub helper: Option<Helper>,
    pub prompt: Option<Prompt>,
    /// What is typed now.
    pub typed: String,
    /// Such as what a reader of fingers wants.
    pub told: String,
    pub stand: Stand,
    pub is_allowed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub text: String,
    pub is_secret: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// The helper has not said anything yet, or checks the answer.
    Waits,
    Asks,
    /// It was wrong. The next question comes, or somebody has to want it.
    Wrong,
    /// There is no helper that could check it.
    Broken,
}

/// What has to be done after a word of the helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    Again,
    Allowed,
}

impl Asked {
    pub fn new(request: Request) -> Self {
        Self {
            request,
            user: 0,
            number: 0,
            helper: None,
            prompt: None,
            typed: String::new(),
            told: String::new(),
            stand: Stand::Waits,
            is_allowed: false,
        }
    }

    pub fn user(&self) -> &User {
        &self.request.users[self.user]
    }

    /// Another helper begins, whose number is this one. Nothing is one that could not be started.
    pub fn begin(&mut self, number: u32, helper: Option<Helper>) {
        let is_wrong = self.stand == Stand::Wrong && helper.is_some();
        self.stand = if is_wrong {
            Stand::Wrong
        } else if helper.is_some() {
            Stand::Waits
        } else {
            Stand::Broken
        };
        (self.number, self.helper, self.prompt) = (number, helper, None);
        self.told.clear();
        forget(std::mem::take(&mut self.typed));
    }

    pub fn hear(&mut self, word: Word) -> Next {
        match word {
            Word::Asks { text, is_secret } => {
                self.prompt = Some(Prompt { text: text.trim_end_matches([':', ' ']).to_string(), is_secret });
                if self.stand != Stand::Wrong {
                    self.stand = Stand::Asks;
                }
                Next::Nothing
            }
            Word::Tells(text) => {
                self.told = text;
                Next::Nothing
            }
            Word::Is(true) => {
                self.is_allowed = true;
                Next::Allowed
            }
            Word::Is(false) => {
                // One that refuses without a question would do so for ever.
                let has_asked = self.prompt.is_some();
                (self.helper, self.stand) = (None, Stand::Wrong);
                if has_asked { Next::Again } else { Next::Nothing }
            }
        }
    }

    /// Sends what is typed. Without a question it does nothing.
    pub fn answer(&mut self) {
        if self.prompt.is_none() || self.is_checked() {
            return;
        }
        let Some(helper) = &mut self.helper else { return };
        self.stand = Stand::Waits;
        if let Err(error) = helper.answer(std::mem::take(&mut self.typed)) {
            complain!("plumora-ask: the helper of polkit does not listen: {error}");
        }
    }

    /// Whether the answer is on its way.
    pub fn is_checked(&self) -> bool {
        self.stand == Stand::Waits && self.prompt.is_some()
    }
}

impl Drop for Asked {
    /// Whoever waits gets an answer, whatever has happened.
    fn drop(&mut self) {
        self.request.done.give(self.is_allowed);
        forget(std::mem::take(&mut self.typed));
    }
}

#[cfg(test)]
mod tests {
    use plumora_bus::Later;

    use super::{Asked, Next, Stand};
    use crate::helper::Word;
    use crate::request::Request;
    use crate::users::User;

    fn asked() -> Asked {
        let user = User { number: 1000, login: "emma".into(), name: "Emma".into() };
        Asked::new(Request {
            cookie: "1".into(),
            message: "Set the time zone".into(),
            action: "org.example.zone".into(),
            program: None,
            users: vec![user],
            done: Later::default(),
        })
    }

    fn asks() -> Word {
        Word::Asks { text: "Password: ".into(), is_secret: true }
    }

    #[test]
    fn a_wrong_password_is_asked_for_again() {
        let mut asked = asked();
        assert_eq!((asked.hear(asks()), asked.stand), (Next::Nothing, Stand::Asks));
        assert_eq!(asked.prompt.as_ref().unwrap().text, "Password");
        assert_eq!((asked.hear(Word::Is(false)), asked.stand), (Next::Again, Stand::Wrong));
        assert_eq!((asked.hear(asks()), asked.stand), (Next::Nothing, Stand::Wrong), "it still says why it asks again");
        assert_eq!(asked.hear(Word::Is(true)), Next::Allowed);
    }

    #[test]
    fn a_no_without_a_question_does_not_go_round() {
        let mut asked = asked();
        asked.hear(Word::Tells("The account is locked".into()));
        assert_eq!((asked.hear(Word::Is(false)), asked.stand), (Next::Nothing, Stand::Wrong));
        assert_eq!(asked.told, "The account is locked");
    }

    #[test]
    fn who_goes_has_not_allowed_it() {
        let mut asked = asked();
        let done = asked.request.done.clone();
        asked.hear(asks());
        drop(asked);
        assert!(!zbus::block_on(done.wait()));
    }
}
