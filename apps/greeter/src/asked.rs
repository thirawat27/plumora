//! What is asked of whoever wants to log in, and what comes of each word of greetd.

use plumora_base::forget;

use crate::talk::Word;

/// What somebody has to type. PAM knows only English texts, and those that everybody meets are said in the language of
/// the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// The name of somebody who is not in the list. PAM does not ask for it.
    Login,
    Password,
    /// The one that has expired.
    OldPassword,
    NewPassword,
    NewAgain,
    Other(String),
}

/// What PAM has said without a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Finger,
    WrongFinger,
    Expired,
    NotTheSame,
    Other { text: String, is_wrong: bool },
}

/// Why nobody gets in this way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// The password has expired, and greetd cannot ask for a new one.
    Expired,
    /// The time of this person is over.
    Ended,
    NotAllowed,
    /// greetd does not answer.
    Gone,
    NoSession,
    /// The desktop did not begin.
    NotBegun(String),
    Other(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    /// Somebody can type.
    #[default]
    Asks,
    /// What was typed is looked at.
    Checks,
    Wrong,
    /// PAM has said yes without a question: this person has no password. Enter is enough.
    Open,
    Refused(Why),
    /// The desktop begins.
    Begins,
}

/// What has to be done after a word of greetd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// The answer that was given before the question.
    Answer,
    /// greetd wants to hear that it was read.
    GoOn,
    Again,
    /// It was the right person.
    Begin,
    /// The desktop comes when this program has gone.
    Leave,
}

#[derive(Default)]
pub struct Asked {
    pub stand: Stand,
    pub question: Option<(Question, bool)>,
    /// What is typed now.
    pub typed: String,
    pub told: Option<Told>,
    /// Somebody has answered before PAM has asked, such as while it waits for a finger.
    pub is_given: bool,
    /// Whether greetd has somebody of whom it wants to know something.
    pub is_begun: bool,
    /// Somebody has shown something: an answer or a finger.
    has_shown: bool,
}

impl Asked {
    /// Somebody else, or the same person from the beginning. What was typed is forgotten.
    pub fn anew(&mut self) {
        forget(std::mem::take(&mut self.typed));
        *self = Self::default();
    }

    /// Another try. What was told before still says why.
    pub fn begin(&mut self) {
        (self.question, self.is_begun, self.has_shown) = (None, true, false);
    }

    /// Asks for a name.
    pub fn ask_login(&mut self) {
        self.anew();
        self.question = Some((Question::Login, false));
    }

    pub fn asks_login(&self) -> bool {
        matches!(self.question, Some((Question::Login, _)))
    }

    /// Whether what is typed can be read by everybody.
    pub fn is_secret(&self) -> bool {
        self.question.as_ref().is_none_or(|(_, is_secret)| *is_secret)
    }

    pub fn is_busy(&self) -> bool {
        matches!(self.stand, Stand::Checks | Stand::Begins)
    }

    pub fn hear(&mut self, word: Word) -> Next {
        if self.stand == Stand::Begins {
            return self.hear_begin(word);
        }
        // It is about somebody who is not asked any more: greetd also answers that it has forgotten them, or cannot.
        if !self.is_begun {
            return Next::Nothing;
        }
        match word {
            Word::Asks { text, is_secret } => {
                self.question = Some((question(&text), is_secret));
                if std::mem::take(&mut self.is_given) {
                    return Next::Answer;
                }
                if self.stand == Stand::Checks {
                    self.stand = Stand::Asks;
                }
                Next::Nothing
            }
            Word::Tells(text) | Word::Fails(text) if text.is_empty() => Next::GoOn,
            Word::Tells(text) => {
                let told = told(text, false);
                self.has_shown |= told == Told::Finger;
                self.told = Some(told);
                Next::GoOn
            }
            Word::Fails(text) => {
                self.told = Some(told(text, true));
                Next::GoOn
            }
            // Nobody has done anything yet, and nobody logs in by looking at the screen.
            Word::Done if !self.has_shown && self.question.is_none() && !self.is_given => {
                self.stand = Stand::Open;
                Next::Nothing
            }
            Word::Done => Next::Begin,
            // The password was right, but PAM wants a new one, and greetd ends here instead of asking for it.
            Word::Wrong(why) | Word::Broken(why) if why.contains("NEW_AUTHTOK_REQD") => self.refuse(Why::Expired),
            Word::Wrong(why) if why.contains("ACCT_EXPIRED") => self.refuse(Why::Ended),
            Word::Wrong(why) if why.contains("PERM_DENIED") => self.refuse(Why::NotAllowed),
            Word::Wrong(_) => {
                // One that refuses without a question would do so for ever.
                let has_asked = self.question.take().is_some();
                // A finger that did not come is nothing wrong.
                let is_wrong = has_asked || self.is_given;
                self.stand = if is_wrong { Stand::Wrong } else { Stand::Asks };
                (self.is_given, self.is_begun) = (false, false);
                if has_asked { Next::Again } else { Next::Nothing }
            }
            Word::Broken(why) => self.refuse(Why::Other(why)),
            Word::Gone(_) => self.refuse(Why::Gone),
        }
    }

    fn hear_begin(&mut self, word: Word) -> Next {
        match word {
            Word::Done => Next::Leave,
            Word::Gone(_) => self.refuse(Why::Gone),
            Word::Wrong(why) | Word::Broken(why) => self.refuse(Why::NotBegun(why)),
            Word::Asks { .. } | Word::Tells(_) | Word::Fails(_) => Next::Nothing,
        }
    }

    pub fn refuse(&mut self, why: Why) -> Next {
        // What PAM has said about it says less.
        self.told.take_if(|_| matches!(why, Why::Expired | Why::Ended));
        (self.stand, self.question, self.is_given, self.is_begun) = (Stand::Refused(why), None, false, false);
        forget(std::mem::take(&mut self.typed));
        Next::Nothing
    }

    /// For what somebody answers now. It can be the beginning of another try.
    pub fn take(&mut self) -> String {
        (self.stand, self.told, self.has_shown) = (Stand::Checks, None, true);
        std::mem::take(&mut self.typed)
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        forget(std::mem::take(&mut self.typed));
    }
}

/// As the modules of Linux-PAM ask. The oldest of them say `UNIX` before `password`.
fn question(text: &str) -> Question {
    let plain = text.trim_end_matches([':', ' ']);
    match plain.to_lowercase().replace("unix ", "").as_str() {
        "" | "password" => Question::Password,
        "current password" | "(current) password" => Question::OldPassword,
        "new password" | "enter new password" => Question::NewPassword,
        "retype new password" => Question::NewAgain,
        _ => Question::Other(plain.to_string()),
    }
}

fn told(text: String, is_wrong: bool) -> Told {
    let small = text.to_lowercase();
    let has = |part: &str| small.contains(part);
    if has("finger") && (is_wrong || has("failed") || has("not recognized")) {
        Told::WrongFinger
    } else if has("finger") {
        Told::Finger
    } else if has("change your password immediately") || has("password has expired") {
        Told::Expired
    } else if has("passwords do not match") {
        Told::NotTheSame
    } else {
        Told::Other { text, is_wrong }
    }
}

#[cfg(test)]
mod tests {
    use super::{Asked, Next, Question, Stand, Told, Why};
    use crate::talk::Word;

    fn asks(text: &str) -> Word {
        Word::Asks { text: text.into(), is_secret: true }
    }

    fn begun() -> Asked {
        let mut asked = Asked::default();
        asked.begin();
        asked
    }

    fn typed(asked: &mut Asked, text: &str) {
        asked.typed = text.into();
        assert_eq!(asked.take(), text);
    }

    #[test]
    fn a_wrong_password_is_asked_for_again() {
        let mut asked = begun();
        assert_eq!(asked.hear(asks("Password:")), Next::Nothing);
        assert_eq!(asked.question, Some((Question::Password, true)));
        typed(&mut asked, "no");
        assert_eq!((asked.hear(Word::Wrong("AUTH_ERR".into())), &asked.stand), (Next::Again, &Stand::Wrong));
        asked.begin();
        assert_eq!((asked.hear(asks("Password:")), &asked.stand), (Next::Nothing, &Stand::Wrong), "it still says why");
        typed(&mut asked, "yes");
        assert_eq!(asked.hear(Word::Done), Next::Begin);
        asked.stand = Stand::Begins;
        assert_eq!(asked.hear(Word::Done), Next::Leave);
    }

    #[test]
    fn an_expired_password_is_replaced_by_a_new_one() {
        let mut asked = begun();
        asked.hear(asks("Password: "));
        typed(&mut asked, "old");
        let expired = "You are required to change your password immediately (password expired).";
        assert_eq!((asked.hear(Word::Fails(expired.into())), &asked.told), (Next::GoOn, &Some(Told::Expired)));
        for (text, is) in [
            ("Current password:", Question::OldPassword),
            ("New password:", Question::NewPassword),
            ("Retype new password:", Question::NewAgain),
            ("Enter new UNIX password:", Question::NewPassword),
        ] {
            assert_eq!((asked.hear(asks(text)), &asked.stand), (Next::Nothing, &Stand::Asks));
            assert_eq!(asked.question, Some((is, true)));
            typed(&mut asked, "x");
        }
        assert_eq!(asked.hear(Word::Fails("Sorry, passwords do not match.".into())), Next::GoOn);
        assert_eq!(asked.told, Some(Told::NotTheSame));
        asked.hear(asks("New password:"));
        typed(&mut asked, "x");
        assert_eq!(asked.hear(Word::Done), Next::Begin);
    }

    #[test]
    fn who_cannot_get_in_hears_why() {
        for (word, why) in [
            (Word::Wrong("pam_acct_mgmt: NEW_AUTHTOK_REQD".into()), Why::Expired),
            (Word::Wrong("pam_acct_mgmt: ACCT_EXPIRED".into()), Why::Ended),
            (Word::Wrong("pam_acct_mgmt: PERM_DENIED".into()), Why::NotAllowed),
            (Word::Broken("no worker".into()), Why::Other("no worker".into())),
            (Word::Gone("broken pipe".into()), Why::Gone),
        ] {
            let mut asked = begun();
            asked.hear(asks("Password:"));
            typed(&mut asked, "right");
            if why == Why::Expired {
                asked.hear(Word::Fails("You are required to change your password immediately.".into()));
            }
            assert_eq!((asked.hear(word), &asked.told), (Next::Nothing, &None));
            assert!(!asked.is_begun && asked.question.is_none());
            assert_eq!(asked.stand, Stand::Refused(why));
        }
        let mut asked = begun();
        asked.stand = Stand::Begins;
        asked.hear(Word::Broken("no".into()));
        assert_eq!(asked.stand, Stand::Refused(Why::NotBegun("no".into())));
    }

    #[test]
    fn a_password_counts_that_was_typed_while_a_finger_was_wanted() {
        let lay = || Word::Tells("Place your finger on the fingerprint reader".into());
        let mut asked = begun();
        assert_eq!((asked.hear(lay()), &asked.told), (Next::GoOn, &Some(Told::Finger)));
        asked.is_given = true;
        asked.stand = Stand::Checks;
        assert_eq!((asked.hear(asks("Password:")), &asked.stand), (Next::Answer, &Stand::Checks));

        let mut asked = begun();
        asked.hear(lay());
        asked.hear(Word::Fails("Failed to match fingerprint".into()));
        assert_eq!(asked.told, Some(Told::WrongFinger));
        assert_eq!(asked.hear(Word::Done), Next::Begin, "the finger was right");
    }

    #[test]
    fn nobody_logs_in_without_doing_anything() {
        let mut asked = begun();
        asked.hear(Word::Tells("Welcome".into()));
        assert_eq!((asked.hear(Word::Done), &asked.stand), (Next::Nothing, &Stand::Open));
    }

    #[test]
    fn a_no_without_a_question_does_not_go_round() {
        let mut asked = begun();
        assert_eq!((asked.hear(Word::Wrong("no".into())), &asked.stand), (Next::Nothing, &Stand::Asks));
        assert!(!asked.is_begun);
    }

    #[test]
    fn a_word_about_the_one_before_is_not_about_the_next() {
        let mut asked = begun();
        asked.ask_login();
        for word in [Word::Broken("unable to send message".into()), Word::Done, Word::Wrong("no".into())] {
            assert_eq!((asked.hear(word), &asked.stand), (Next::Nothing, &Stand::Asks));
            assert!(asked.asks_login());
        }
    }

    #[test]
    fn another_question_stays_as_pam_asks_it() {
        let mut asked = begun();
        asked.hear(Word::Asks { text: "Code of the phone:".into(), is_secret: false });
        assert_eq!(asked.question, Some((Question::Other("Code of the phone".into()), false)));
        assert!(!asked.is_secret());
        asked.typed = "12".into();
        asked.anew();
        assert!(asked.typed.is_empty() && asked.is_secret());
    }
}
