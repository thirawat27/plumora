//! What a browser asks for. It can be anything, so only little of it is read and nothing of it names a file here.

use std::io::{self, Read};
use std::time::{Duration, Instant};

use plumora_base::unescaped;

/// Of all lines at the beginning together.
const MOST: usize = 8 << 10;
/// For all of them, so that nobody keeps a place by sending one letter now and then.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub way: Way,
    /// What stands behind the secret word, such as `/2`.
    pub rest: String,
    /// The name that stands behind `?name=`.
    pub name: Option<String>,
    /// How much comes behind these lines.
    pub long: Option<u64>,
    /// The browser waits for a word before it sends.
    pub waits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Get,
    Head,
    Put,
}

/// With which number it is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Broken = 400,
    /// Also for a wrong word, so that nobody hears that there is something.
    Nothing = 404,
    NotSo = 405,
    TooLong = 431,
    Gone = 0,
}

/// Reads the lines at the beginning, and what came together with them.
pub fn head(from: &mut impl Read) -> Result<(Vec<u8>, Vec<u8>), Refused> {
    let (mut all, mut part, begun) = (Vec::new(), [0; 1024], Instant::now());
    loop {
        let count = match from.read(&mut part) {
            Ok(0) => return Err(Refused::Gone),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(Refused::Gone),
        };
        // The end may lie over two parts.
        let before = all.len().saturating_sub(3);
        all.extend_from_slice(&part[..count]);
        if let Some(at) = all[before..].windows(4).position(|four| four == b"\r\n\r\n") {
            let rest = all.split_off(before + at + 4);
            return Ok((all, rest));
        }
        if all.len() > MOST {
            return Err(Refused::TooLong);
        }
        if begun.elapsed() > PATIENCE {
            return Err(Refused::Gone);
        }
    }
}

impl Request {
    /// `word` is the secret one, with which every path begins.
    pub fn read(head: &[u8], word: &str) -> Result<Self, Refused> {
        let head = std::str::from_utf8(head).map_err(|_| Refused::Broken)?;
        let mut lines = head.split("\r\n");
        let mut words = lines.next().unwrap_or_default().split(' ');
        let (way, path, kind) = (words.next(), words.next(), words.next());
        if words.next().is_some() || !kind.is_some_and(|kind| kind.starts_with("HTTP/1.")) {
            return Err(Refused::Broken);
        }
        let (path, query) = path.map(|path| path.split_once('?').unwrap_or((path, ""))).ok_or(Refused::Broken)?;
        let rest = path.strip_prefix('/').and_then(|path| path.strip_prefix(word)).ok_or(Refused::Nothing)?;
        if !rest.is_empty() && !rest.starts_with('/') {
            return Err(Refused::Nothing);
        }
        let way = match way {
            Some("GET") => Way::Get,
            Some("HEAD") => Way::Head,
            Some("PUT") => Way::Put,
            _ => return Err(Refused::NotSo),
        };
        let (mut long, mut waits) = (None, false);
        for line in lines.filter(|line| !line.is_empty()) {
            let (name, value) = line.split_once(':').ok_or(Refused::Broken)?;
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                let is_number = !value.is_empty() && value.bytes().all(|sign| sign.is_ascii_digit());
                let value = value.parse().ok().filter(|_| is_number).ok_or(Refused::Broken)?;
                // Two that differ are a trick.
                if long.replace(value).is_some_and(|known| known != value) {
                    return Err(Refused::Broken);
                }
            } else if name.eq_ignore_ascii_case("transfer-encoding") {
                return Err(Refused::Broken);
            } else if name.eq_ignore_ascii_case("expect") {
                waits = value.eq_ignore_ascii_case("100-continue");
            }
        }
        let name = query.split('&').find_map(|part| part.strip_prefix("name="));
        let name = name.map(|name| unescaped(name).to_string_lossy().into_owned());
        Ok(Self { way, rest: rest.into(), name, long, waits })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use super::{Refused, Request, Way, head};

    fn read(text: &str) -> Result<Request, Refused> {
        Request::read(text.as_bytes(), "word")
    }

    #[test]
    fn a_request_is_read() {
        let all = read("GET /word/2 HTTP/1.1\r\nHost: a\r\n\r\n").unwrap();
        assert_eq!((all.way, all.rest.as_str(), all.name, all.long), (Way::Get, "/2", None, None));
        let text = "PUT /word?a=1&name=%E0%B8%81+a.txt HTTP/1.1\r\nCONTENT-LENGTH: 7\r\nExpect: 100-Continue\r\n\r\n";
        let all = read(text).unwrap();
        assert_eq!((all.way, all.rest.as_str(), all.name.as_deref()), (Way::Put, "", Some("ก+a.txt")));
        assert_eq!((all.long, all.waits), (Some(7), true));
    }

    #[test]
    fn what_is_wrong_is_refused() {
        for (text, why) in [
            ("", Refused::Broken),
            ("GET /word\r\n\r\n", Refused::Broken),
            ("GET /word HTTP/2\r\n\r\n", Refused::Broken),
            ("GET /word x HTTP/1.1\r\n\r\n", Refused::Broken),
            ("GET /word HTTP/1.1\r\nodd\r\n\r\n", Refused::Broken),
            ("PUT /word HTTP/1.1\r\nContent-Length: +7\r\n\r\n", Refused::Broken),
            ("PUT /word HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n\r\n", Refused::Broken),
            ("PUT /word HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n", Refused::Broken),
            ("PUT /word HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n", Refused::Broken),
            ("POST /word HTTP/1.1\r\n\r\n", Refused::NotSo),
            ("GET / HTTP/1.1\r\n\r\n", Refused::Nothing),
            ("GET /wor HTTP/1.1\r\n\r\n", Refused::Nothing),
            ("GET /words HTTP/1.1\r\n\r\n", Refused::Nothing),
            ("GET http://a/word HTTP/1.1\r\n\r\n", Refused::Nothing),
        ] {
            assert_eq!(read(text), Err(why), "{text}");
        }
    }

    /// Gives one byte at a time.
    struct Slow(Cursor<Vec<u8>>);

    impl Read for Slow {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(&mut to[..1])
        }
    }

    #[test]
    fn only_little_is_read() {
        let text = b"GET / HTTP/1.1\r\n\r\nmore";
        assert_eq!(head(&mut Cursor::new(text)), Ok((text[..18].to_vec(), b"more".to_vec())));
        assert_eq!(head(&mut Slow(Cursor::new(text.to_vec()))), Ok((text[..18].to_vec(), Vec::new())));
        assert_eq!(head(&mut Cursor::new(vec![b'a'; 1 << 20])), Err(Refused::TooLong));
        assert_eq!(head(&mut Cursor::new(b"GET /")), Err(Refused::Gone));
    }
}
