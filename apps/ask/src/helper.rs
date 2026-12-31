//! Talks with the helper of polkit, which checks the password as root and tells polkit about it. Newer ones wait at a
//! socket, older ones are started. Both speak in lines.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::{hint, thread};

use plumora_base::clean;

const SOCKET: &str = "/run/polkit/agent-helper.socket";
/// Where the distributions keep it.
const PROGRAMS: [&str; 6] = [
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
    "/usr/local/libexec/polkit-agent-helper-1",
    "/run/wrappers/bin/polkit-agent-helper-1",
];
/// A longer line is none of the helper.
const LONGEST: u64 = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// It waits for an answer.
    Asks { text: String, is_secret: bool },
    /// Such as "Place your finger on the reader".
    Tells(String),
    /// Whether it was right. It is over with this.
    Is(bool),
}

/// It ends when nobody has this any more.
pub struct Helper {
    way: Way,
}

enum Way {
    Socket(UnixStream),
    Process(Option<(Child, ChildStdin)>),
}

/// Begins to check this user. `tell` gets what the helper says, in another thread, and always one [`Word::Is`] at last.
pub fn begin(login: &str, cookie: &str, tell: impl Fn(Word) + Send + 'static) -> io::Result<Helper> {
    if let Ok(socket) = UnixStream::connect(SOCKET) {
        return over(socket, login, cookie, tell);
    }
    let program = PROGRAMS.iter().map(Path::new).find(|path| path.is_file());
    let program = program.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "polkit has no helper here"))?;
    with(program, login, cookie, tell)
}

fn over(socket: UnixStream, login: &str, cookie: &str, tell: impl Fn(Word) + Send + 'static) -> io::Result<Helper> {
    let output = socket.try_clone()?;
    let mut helper = Helper { way: Way::Socket(socket) };
    helper.write(login)?;
    helper.write(cookie)?;
    thread::spawn(move || listen(output, tell));
    Ok(helper)
}

fn with(program: &Path, login: &str, cookie: &str, tell: impl Fn(Word) + Send + 'static) -> io::Result<Helper> {
    let mut process = Command::new(program).arg(login).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let (Some(input), Some(output)) = (process.stdin.take(), process.stdout.take()) else {
        return Err(io::Error::other("the helper has no input"));
    };
    let mut helper = Helper { way: Way::Process(Some((process, input))) };
    helper.write(cookie)?;
    thread::spawn(move || listen(output, tell));
    Ok(helper)
}

impl Helper {
    /// Nothing of the answer stays here.
    pub fn answer(&mut self, answer: String) -> io::Result<()> {
        let sent = self.write(&answer);
        forget(answer);
        sent
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        if line.contains(['\n', '\0']) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "more than a line"));
        }
        let input: &mut dyn Write = match &mut self.way {
            Way::Socket(socket) => socket,
            Way::Process(Some((_, input))) => input,
            Way::Process(None) => return Err(io::ErrorKind::BrokenPipe.into()),
        };
        input.write_all(line.as_bytes())?;
        input.write_all(b"\n")
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        match &mut self.way {
            // The thread that listens still has the other half.
            Way::Socket(socket) => drop(socket.shutdown(Shutdown::Both)),
            Way::Process(process) => {
                let Some((mut process, input)) = process.take() else { return };
                drop(input);
                // It belongs to root, so that it may have to end by itself, and nobody waits for that.
                let _ = process.kill();
                thread::spawn(move || process.wait());
            }
        }
    }
}

/// Writes over a password that is not needed any more.
pub fn forget(secret: String) {
    let mut bytes = secret.into_bytes();
    bytes.fill(0);
    hint::black_box(&bytes);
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
        let word = read(&String::from_utf8_lossy(&line));
        let is_last = matches!(word, Some(Word::Is(_)));
        if let Some(word) = word {
            tell(word);
        }
        if is_last {
            return;
        }
    }
}

fn read(line: &str) -> Option<Word> {
    let line = unescaped(line.trim_end_matches('\n'));
    let (kind, text) = line.split_once(' ').unwrap_or((&line, ""));
    let text = clean(text.trim());
    match kind {
        "PAM_PROMPT_ECHO_OFF" => Some(Word::Asks { text, is_secret: true }),
        "PAM_PROMPT_ECHO_ON" => Some(Word::Asks { text, is_secret: false }),
        "PAM_ERROR_MSG" | "PAM_TEXT_INFO" => Some(Word::Tells(text)),
        "SUCCESS" => Some(Word::Is(true)),
        "FAILURE" => Some(Word::Is(false)),
        _ => None,
    }
}

/// The helper writes what is not plain ASCII as in C, such as `\340\270\243`.
fn unescaped(line: &str) -> String {
    let (mut bytes, mut out) = (line.bytes().peekable(), Vec::new());
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        let mut number = 0;
        let mut digits = 0;
        while digits < 3
            && let Some(digit @ b'0'..=b'7') = bytes.peek().copied()
        {
            number = number * 8 + u32::from(digit - b'0');
            digits += 1;
            bytes.next();
        }
        out.push(match digits {
            0 => match bytes.next() {
                Some(b'n' | b'r' | b't' | b'b' | b'f' | b'v') => b' ',
                Some(other) => other,
                None => b'\\',
            },
            _ => (number & 0xFF) as u8,
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::channel;
    use std::thread;

    use super::{Word, listen, over, read};

    #[test]
    fn the_lines_of_the_helper() {
        let asks = |text: &str, is_secret| Some(Word::Asks { text: text.into(), is_secret });
        assert_eq!(read("PAM_PROMPT_ECHO_OFF Password: \n"), asks("Password:", true));
        assert_eq!(read("PAM_PROMPT_ECHO_ON Code:\n"), asks("Code:", false));
        assert_eq!(
            read("PAM_PROMPT_ECHO_OFF \\340\\270\\243\\340\\270\\253\\340\\270\\261\\340\\270\\252:\n"),
            asks("รหัส:", true)
        );
        assert_eq!(read("PAM_TEXT_INFO Place your finger\\n\n"), Some(Word::Tells("Place your finger".into())));
        assert_eq!(read("PAM_ERROR_MSG a \\\"b\\\" \\\\c\n"), Some(Word::Tells("a \"b\" \\c".into())));
        assert_eq!((read("SUCCESS\n"), read("FAILURE\n")), (Some(Word::Is(true)), Some(Word::Is(false))));
        assert_eq!((read("SUCCESSFUL\n"), read("\n"), read("\\")), (None, None, None));
    }

    #[test]
    fn who_goes_without_a_word_has_not_said_yes() {
        for text in ["", "PAM_TEXT_INFO hello\n", "SUCCESS", &"a".repeat(40_000)] {
            let (sender, heard) = channel();
            listen(text.as_bytes(), move |word| drop(sender.send(word)));
            assert_eq!(heard.iter().last(), Some(Word::Is(false)), "{} letters", text.len());
        }
    }

    #[test]
    fn a_password_goes_to_the_socket() {
        let (ours, its) = UnixStream::pair().unwrap();
        let helper = thread::spawn(move || {
            let mut lines = BufReader::new(its.try_clone().unwrap()).lines().map(Result::unwrap);
            assert_eq!((lines.next().unwrap(), lines.next().unwrap()), ("emma".into(), "1-abc".into()));
            (&its).write_all(b"PAM_PROMPT_ECHO_OFF Password: \n").unwrap();
            let is_right = lines.next().unwrap() == "open sesame";
            (&its).write_all(if is_right { b"SUCCESS\n" } else { b"FAILURE\n" }).unwrap();
        });
        let (sender, heard) = channel();
        let mut asked = over(ours, "emma", "1-abc", move |word| drop(sender.send(word))).unwrap();
        assert!(matches!(heard.recv().unwrap(), Word::Asks { is_secret: true, .. }));
        assert!(asked.answer("two\nlines".into()).is_err(), "it could be taken for another answer");
        asked.answer("open sesame".into()).unwrap();
        assert_eq!(heard.recv().unwrap(), Word::Is(true));
        helper.join().unwrap();
    }
}
