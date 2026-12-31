//! Talking with greetd in a thread of its own: it answers only when PAM has, and that can take as long as a finger.

use std::collections::VecDeque;
use std::io;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use plumora_base::{clean_to, complain};

use crate::protocol::{Ask, Fault, Kind, Reply, read, write};

/// What greetd says is shown, and nobody reads more.
const LONGEST: usize = 400;

/// What the screen hears of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// Everything that was asked has the right answer, or the session begins.
    Done,
    Asks {
        text: String,
        is_secret: bool,
    },
    Tells(String),
    /// Something was wrong, and it goes on.
    Fails(String),
    /// It was not the right person, and why. It is over with this.
    Wrong(String),
    /// It did not work, whoever it was. It is over with this too.
    Broken(String),
    /// Nobody answers.
    Gone(String),
}

/// The number says to which try it belongs, for the one who hears the answers.
type Asked = (u32, Ask);

pub struct Talk(Sender<Asked>);

impl Talk {
    /// `tell` hears one word for each thing that is asked, except for what nobody waits for any more.
    pub fn begin(place: Option<PathBuf>, tell: impl Fn(u32, Word) + Send + 'static) -> Self {
        let (asks, asked) = channel();
        thread::spawn(move || serve(place, &asked, &tell));
        Self(asks)
    }

    /// Whoever was asked before is left alone.
    pub fn create(&self, number: u32, username: String) {
        self.say(number, Ask::CreateSession { username });
    }

    pub fn answer(&self, number: u32, response: Option<String>) {
        self.say(number, Ask::PostAuthMessageResponse { response });
    }

    pub fn start(&self, number: u32, cmd: Vec<String>, env: Vec<String>) {
        self.say(number, Ask::StartSession { cmd, env });
    }

    pub fn cancel(&self, number: u32) {
        self.say(number, Ask::CancelSession);
    }

    fn say(&self, number: u32, ask: Ask) {
        // The thread lives as long as this.
        let _ = self.0.send((number, ask));
    }
}

fn serve(place: Option<PathBuf>, asked: &Receiver<Asked>, tell: &dyn Fn(u32, Word)) {
    let mut link = None;
    let mut waiting = VecDeque::new();
    loop {
        if waiting.is_empty() {
            let Ok(next) = asked.recv() else { return };
            waiting.push_back(next);
        }
        waiting.extend(asked.try_iter());
        // Whoever chooses one person after the other waits only for the last one.
        let is_begin = |(_, ask): &Asked| matches!(ask, Ask::CreateSession { .. } | Ask::CancelSession);
        if let Some(last) = waiting.iter().rposition(is_begin) {
            waiting.drain(..last).for_each(|(_, ask)| ask.forget());
        }
        let Some((number, ask)) = waiting.pop_front() else { continue };
        let word = match exchange(&mut link, place.as_ref(), ask) {
            Ok(reply) => heard(reply),
            Err(error) => {
                link = None;
                complain!("plumora-greeter: greetd does not answer: {error}");
                Word::Gone(error.to_string())
            }
        };
        tell(number, word);
    }
}

fn exchange(link: &mut Option<UnixStream>, place: Option<&PathBuf>, ask: Ask) -> io::Result<Reply> {
    let link = match link {
        Some(link) => link,
        none => {
            let place = place.ok_or_else(|| io::Error::other("GREETD_SOCK is not set"))?;
            none.insert(UnixStream::connect(place)?)
        }
    };
    if matches!(ask, Ask::CreateSession { .. }) {
        // There can be one that was begun before, also by a login screen that has crashed. Without one it does nothing.
        write(link, Ask::CancelSession)?;
        read(link)?;
    }
    write(link, ask)?;
    read(link)
}

fn heard(reply: Reply) -> Word {
    let plain = |text: &str| clean_to(text, LONGEST);
    match reply {
        Reply::Success => Word::Done,
        Reply::Error { error_type: Fault::AuthError, description } => Word::Wrong(plain(&description)),
        Reply::Error { error_type: Fault::Error, description } => Word::Broken(plain(&description)),
        Reply::AuthMessage { auth_message_type, auth_message } => {
            let text = plain(&auth_message);
            match auth_message_type {
                Kind::Visible => Word::Asks { text, is_secret: false },
                Kind::Secret => Word::Asks { text, is_secret: true },
                Kind::Info => Word::Tells(text),
                Kind::Error => Word::Fails(text),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::Duration;

    use super::{Talk, Word};

    fn say(link: &mut UnixStream, text: &str) {
        link.write_all(&u32::try_from(text.len()).unwrap().to_ne_bytes()).unwrap();
        link.write_all(text.as_bytes()).unwrap();
    }

    fn hear(link: &mut UnixStream) -> Option<String> {
        let mut long = [0; 4];
        link.read_exact(&mut long).ok()?;
        let mut text = vec![0; u32::from_ne_bytes(long) as usize];
        link.read_exact(&mut text).ok()?;
        String::from_utf8(text).ok()
    }

    /// Stands in for greetd: `does` gets each message and says what comes back. Nothing ends it.
    fn stand_in(name: &str, does: impl Fn(&str) -> Option<&'static str> + Send + 'static) -> PathBuf {
        let place = std::env::temp_dir().join(format!("plumora-greetd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_file(&place);
        let listener = UnixListener::bind(&place).unwrap();
        thread::spawn(move || {
            for mut link in listener.incoming().flatten() {
                while let Some(text) = hear(&mut link) {
                    let Some(reply) = does(&text) else { break };
                    say(&mut link, reply);
                }
            }
        });
        place
    }

    fn talk(place: Option<PathBuf>) -> (Talk, impl Fn() -> (u32, Word)) {
        let (tells, heard): (_, Receiver<(u32, Word)>) = channel();
        let talk = Talk::begin(place, move |number, word| drop(tells.send((number, word))));
        (talk, move || heard.recv_timeout(Duration::from_secs(5)).expect("it says nothing"))
    }

    const DONE: &str = r#"{"type":"success"}"#;
    const PASSWORD: &str = r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#;
    const CODE: &str = r#"{"type":"auth_message","auth_message_type":"visible","auth_message":"Code:"}"#;
    const FINGER: &str = r#"{"type":"auth_message","auth_message_type":"info","auth_message":"Lay\nit"}"#;
    const NO: &str = r#"{"type":"error","error_type":"auth_error","description":"pam_authenticate: AUTH_ERR"}"#;

    #[test]
    fn a_wrong_answer_a_right_one_and_a_second_question() {
        let place = stand_in("right", |text| {
            Some(match text {
                _ if text.contains("cancel_session") || text.contains("start_session") => DONE,
                _ if text.contains("create_session") => PASSWORD,
                _ if text.contains("open sesame") => CODE,
                _ if text.contains("null") => PASSWORD,
                _ if text.contains("1234") => DONE,
                _ if text.contains("finger") => FINGER,
                _ => NO,
            })
        });
        let (talk, next) = talk(Some(place.clone()));
        let password = Word::Asks { text: "Password:".into(), is_secret: true };
        talk.create(1, "emma".into());
        assert_eq!(next(), (1, password.clone()));
        talk.answer(1, Some("no".into()));
        assert_eq!(next(), (1, Word::Wrong("pam_authenticate: AUTH_ERR".into())));
        talk.create(2, "emma".into());
        assert_eq!(next(), (2, password.clone()));
        talk.answer(2, Some("finger".into()));
        assert_eq!(next(), (2, Word::Tells("Lay it".into())));
        talk.answer(2, None);
        assert_eq!(next(), (2, password));
        talk.answer(2, Some("open sesame".into()));
        assert_eq!(next(), (2, Word::Asks { text: "Code:".into(), is_secret: false }));
        talk.answer(2, Some("1234".into()));
        assert_eq!(next(), (2, Word::Done));
        talk.start(2, vec!["sway".into()], Vec::new());
        assert_eq!(next(), (2, Word::Done));
        std::fs::remove_file(place).unwrap();
    }

    #[test]
    fn greetd_can_go_and_come_back() {
        let (talk, next) = talk(None);
        talk.create(1, "emma".into());
        assert!(matches!(next(), (1, Word::Gone(_))));

        let place = stand_in("goes", |text| (!text.contains("null")).then_some(PASSWORD));
        let (talk, next) = self::talk(Some(place.clone()));
        talk.create(1, "emma".into());
        assert!(matches!(next(), (1, Word::Asks { .. })));
        talk.answer(1, None);
        assert!(matches!(next(), (1, Word::Gone(_))), "it has hung up");
        talk.create(2, "emma".into());
        assert!(matches!(next(), (2, Word::Asks { .. })), "it is there again");
        std::fs::remove_file(place).unwrap();
    }

    #[test]
    fn only_the_last_of_those_who_were_chosen_in_a_hurry_is_asked() {
        let place = stand_in("hurry", |text| {
            if text.contains("slow") {
                thread::sleep(Duration::from_millis(300));
            }
            Some(PASSWORD)
        });
        let (talk, next) = talk(Some(place.clone()));
        talk.create(1, "slow".into());
        thread::sleep(Duration::from_millis(100));
        for (number, name) in [(2, "slow"), (3, "slow"), (4, "bob")] {
            talk.create(number, name.into());
        }
        assert_eq!([next().0, next().0], [1, 4]);
        std::fs::remove_file(place).unwrap();
    }
}
