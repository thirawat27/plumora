//! What greetd and a login screen say to each other, as in greetd-ipc(7): the length of a message in the order of bytes
//! of this computer, and then the message in JSON. Each question gets one answer.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};

use plumora_base::forget;

/// greetd says nothing longer.
const LONGEST: u32 = 64 * 1024;

/// It has no `Debug`, so that no password comes into a message by mistake.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ask {
    CreateSession {
        username: String,
    },
    /// Nothing is the answer to what was only told.
    PostAuthMessageResponse {
        response: Option<String>,
    },
    StartSession {
        cmd: Vec<String>,
        env: Vec<String>,
    },
    CancelSession,
}

impl Ask {
    /// Nothing of a password stays here.
    pub fn forget(self) {
        if let Self::PostAuthMessageResponse { response: Some(secret) } = self {
            forget(secret);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A question whose answer everybody may see.
    Visible,
    Secret,
    Info,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    Error,
    /// It was not the right person.
    AuthError,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Reply {
    Success,
    Error { error_type: Fault, description: String },
    AuthMessage { auth_message_type: Kind, auth_message: String },
}

/// Nothing of a password stays here.
pub fn write(to: &mut impl Write, ask: Ask) -> io::Result<()> {
    // JSON makes six letters of one at the most. With enough room it never moves, which would leave a copy behind.
    let secret = match &ask {
        Ask::PostAuthMessageResponse { response: Some(secret) } => secret.len(),
        _ => 0,
    };
    let mut text = Vec::with_capacity(4 + 128 + 6 * secret);
    text.extend([0; 4]);
    let written = serde_json::to_writer(&mut text, &ask).map_err(io::Error::from).and_then(|()| {
        let long = u32::try_from(text.len() - 4).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        text[..4].copy_from_slice(&long.to_ne_bytes());
        to.write_all(&text)
    });
    text.fill(0);
    std::hint::black_box(&text);
    ask.forget();
    written
}

pub fn read(from: &mut impl Read) -> io::Result<Reply> {
    let mut long = [0; 4];
    from.read_exact(&mut long)?;
    let long = u32::from_ne_bytes(long);
    if long > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = vec![0; long as usize];
    from.read_exact(&mut text)?;
    Ok(serde_json::from_slice(&text)?)
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;

    use super::{Ask, Fault, Kind, Reply, read, write};

    fn framed(text: &str) -> Vec<u8> {
        [&u32::try_from(text.len()).unwrap().to_ne_bytes(), text.as_bytes()].concat()
    }

    #[test]
    fn greetd_understands_what_is_written() {
        let answer = |response: Option<&str>| Ask::PostAuthMessageResponse { response: response.map(String::from) };
        for (ask, text) in [
            (Ask::CreateSession { username: "emma".into() }, r#"{"type":"create_session","username":"emma"}"#),
            (answer(Some("o\"\u{1}ก")), r#"{"type":"post_auth_message_response","response":"o\"\u0001ก"}"#),
            (answer(None), r#"{"type":"post_auth_message_response","response":null}"#),
            (
                Ask::StartSession { cmd: vec!["sway".into()], env: vec!["A=b".into()] },
                r#"{"type":"start_session","cmd":["sway"],"env":["A=b"]}"#,
            ),
            (Ask::CancelSession, r#"{"type":"cancel_session"}"#),
        ] {
            let mut written = Vec::new();
            write(&mut written, ask).unwrap();
            assert_eq!(written, framed(text));
        }
    }

    #[test]
    fn what_greetd_says_is_understood() {
        let read = |text: &str| read(&mut framed(text).as_slice());
        assert_eq!(read(r#"{"type":"success"}"#).unwrap(), Reply::Success);
        assert_eq!(
            read(r#"{"type":"error","error_type":"auth_error","description":"no"}"#).unwrap(),
            Reply::Error { error_type: Fault::AuthError, description: "no".into() }
        );
        assert_eq!(
            read(r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#).unwrap(),
            Reply::AuthMessage { auth_message_type: Kind::Secret, auth_message: "Password: ".into() }
        );
        assert_eq!(read("{}").unwrap_err().kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn a_message_that_is_not_whole_is_none() {
        let whole = framed(r#"{"type":"success"}"#);
        for end in 0..whole.len() {
            assert_eq!(read(&mut &whole[..end]).unwrap_err().kind(), ErrorKind::UnexpectedEof, "{end}");
        }
        let huge = [u32::MAX.to_ne_bytes().as_slice(), b"{}"].concat();
        assert_eq!(read(&mut huge.as_slice()).unwrap_err().kind(), ErrorKind::InvalidData);
    }
}
