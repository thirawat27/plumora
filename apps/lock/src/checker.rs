//! The process that asks PAM, and talking with it. Each try has a new one. It says one thing in each line, and gets one
//! answer in each.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::thread;

use plumora_base::{User, clean, complain, forget};
use serde::{Deserialize, Serialize};

use crate::pam::{Line, Pam};

/// The same program, as the one that asks PAM.
pub const CHECK: &str = "check";
/// A longer line is none of it.
const LONGEST: u64 = 16 * 1024;

/// How somebody shows who they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// As PAM is set up on this computer.
    Usual,
    /// Nothing but this.
    Finger,
    Key,
}

impl Way {
    /// For the process itself.
    const fn word(self) -> Option<&'static str> {
        match self {
            Self::Usual => None,
            Self::Finger => Some("finger"),
            Self::Key => Some("key"),
        }
    }

    pub fn of(word: Option<&str>) -> Self {
        [Self::Finger, Self::Key].into_iter().find(|way| word.is_some() && way.word() == word).unwrap_or(Self::Usual)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Word {
    /// It waits for an answer.
    Asks {
        text: String,
        is_secret: bool,
    },
    Tells(String),
    /// Something was wrong, and it goes on.
    Fails(String),
    /// Whether it was right. It is over with this.
    Is(bool),
    /// Nobody can say it, and this is why. It is over with this too.
    Broken(String),
}

/// For the process itself.
pub fn serve(way: Way) -> ExitCode {
    let mut input = BufReader::new(io::stdin().lock());
    let is = User::of(User::own_number()).ok_or("this user is not known".to_string()).and_then(|user| {
        let mut talk = |line| match line {
            Line::Tells(text) => {
                say(&Word::Tells(text));
                None
            }
            Line::Fails(text) => {
                say(&Word::Fails(text));
                None
            }
            Line::Asks { text, is_secret } => {
                say(&Word::Asks { text, is_secret });
                let mut answer = String::new();
                let read = (&mut input).take(LONGEST).read_line(&mut answer);
                if !matches!(read, Ok(1..)) || answer.pop() != Some('\n') {
                    forget(answer);
                    return None;
                }
                Some(answer)
            }
        };
        let pam = match way {
            Way::Usual => Pam::load(),
            Way::Finger => Pam::for_finger(),
            Way::Key => Pam::for_key(),
        };
        pam?.check(&user.login, &mut talk)
    });
    say(&is.map_or_else(Word::Broken, Word::Is));
    ExitCode::SUCCESS
}

fn say(word: &Word) {
    let line = serde_json::to_string(word).unwrap_or_default();
    let mut out = io::stdout().lock();
    // Whoever does not hear it any more has gone.
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// It ends when nobody has this any more.
pub struct Checker {
    process: Option<(Child, ChildStdin)>,
}

impl Checker {
    /// `tell` gets what it says, in another thread, and always one [`Word::Is`] or [`Word::Broken`] at last.
    pub fn begin(way: Way, tell: impl Fn(Word) + Send + 'static) -> io::Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .arg(CHECK)
            .args(way.word())
            .env_clear()
            .envs(std::env::vars_os().filter(|(name, _)| name != "WAYLAND_SOCKET"));
        Self::with(&mut command, tell)
    }

    fn with(command: &mut Command, tell: impl Fn(Word) + Send + 'static) -> io::Result<Self> {
        let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (Some(input), Some(output)) = (process.stdin.take(), process.stdout.take()) else {
            return Err(io::Error::other("the checker has no input"));
        };
        thread::spawn(move || listen(output, tell));
        Ok(Self { process: Some((process, input)) })
    }

    /// Nothing of the answer stays here. One of several lines is none.
    pub fn answer(&mut self, answer: String) {
        let Some((_, input)) = &mut self.process else { return };
        let line: &[u8] = if answer.contains(['\n', '\0']) { b"" } else { answer.as_bytes() };
        if let Err(error) = input.write_all(line).and_then(|()| input.write_all(b"\n")) {
            complain!("plumora-lock: whoever asks PAM does not listen: {error}");
        }
        forget(answer);
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        let Some((mut process, input)) = self.process.take() else { return };
        drop(input);
        let _ = process.kill();
        // Nobody waits for it.
        thread::spawn(move || process.wait());
    }
}

fn listen(output: impl Read, tell: impl Fn(Word)) {
    let mut output = BufReader::new(output);
    loop {
        let mut line = Vec::new();
        match (&mut output).take(LONGEST).read_until(b'\n', &mut line) {
            Ok(1..) if line.ends_with(b"\n") => {}
            // It has ended without a word, and so it has not said yes.
            _ => return tell(Word::Is(false)),
        }
        // Modules of PAM may write something else there.
        let Ok(word) = serde_json::from_slice(&line) else { continue };
        let is_last = matches!(word, Word::Is(_) | Word::Broken(_));
        tell(match word {
            Word::Asks { text, is_secret } => Word::Asks { text: clean(text.trim()), is_secret },
            Word::Tells(text) => Word::Tells(clean(text.trim())),
            Word::Fails(text) => Word::Fails(clean(text.trim())),
            other => other,
        });
        if is_last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::mpsc::channel;

    use super::{Checker, Word, listen};

    #[test]
    fn who_goes_without_a_word_has_not_said_yes() {
        for text in ["", "{\"Tells\":\"hello\"}\n", "{\"Is\":true}", "true\n", "{\"Is\":1}\n", &"a".repeat(40_000)] {
            let (sender, heard) = channel();
            listen(text.as_bytes(), move |word| drop(sender.send(word)));
            assert_eq!(heard.iter().last(), Some(Word::Is(false)), "{text:.40}");
        }
    }

    #[test]
    fn an_answer_goes_there_and_the_word_comes_back() {
        const ASKS: &str = r#"echo '{"Asks":{"text":"Password: ","is_secret":true}}'; read -r it
            [ "$it" = "open sesame" ] && echo '{"Is":true}' || echo '{"Is":false}'"#;
        for (answer, is) in [("open sesame", true), ("two\nopen sesame", false), ("", false)] {
            let (sender, heard) = channel();
            let mut checker =
                Checker::with(Command::new("sh").args(["-c", ASKS]), move |word| drop(sender.send(word))).unwrap();
            assert_eq!(heard.recv().unwrap(), Word::Asks { text: "Password:".into(), is_secret: true });
            checker.answer(answer.into());
            assert_eq!(heard.recv().unwrap(), Word::Is(is), "{answer:?}");
        }
    }
}
