//! Messages as lines.

use std::io::{self, Read};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// Nobody has so much to say. Without an end a mistake on the other side would fill the memory.
const LONGEST: usize = 4 << 20;

pub fn line(message: &impl Serialize) -> String {
    let mut line = serde_json::to_string(message).expect("our messages have only names as keys");
    line.push('\n');
    line
}

/// Collects what arrives until a line is whole.
#[derive(Debug, Default)]
pub struct Lines(Vec<u8>);

impl Lines {
    /// Reads once, and returns the messages that are whole now. With nothing more to come it is an error.
    pub fn read<T: DeserializeOwned>(&mut self, mut from: impl Read) -> io::Result<Vec<T>> {
        let mut part = [0; 8192];
        let count = from.read(&mut part)?;
        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.0.extend_from_slice(&part[..count]);
        let mut messages = Vec::new();
        if let Some(end) = part[..count].iter().rposition(|byte| *byte == b'\n') {
            let rest = self.0.split_off(self.0.len() - count + end + 1);
            let whole = std::mem::replace(&mut self.0, rest);
            for line in whole.split(|byte| *byte == b'\n').filter(|line| !line.is_empty()) {
                messages.push(serde_json::from_slice(line)?);
            }
        }
        if self.0.len() > LONGEST {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "a message without an end"));
        }
        Ok(messages)
    }
}

#[cfg(test)]
mod tests {
    use super::{Lines, line};
    use crate::message::{Act, Ask, Topic};

    #[test]
    fn messages_arrive_however_they_are_cut() {
        let word = "two\nlines, ไทย".to_string();
        let all = [Ask::Follow(vec![Topic::Settings]), Ask::Act(7, Act::Set { name: "a.b".into(), word })];
        let text: String = all.iter().map(line).collect();
        assert_eq!(text.lines().count(), 2);
        for size in 1..=text.len() {
            let mut lines = Lines::default();
            let mut heard: Vec<Ask> = Vec::new();
            for part in text.as_bytes().chunks(size) {
                heard.extend(lines.read(part).unwrap());
            }
            assert_eq!(heard, all, "in parts of {size}");
        }
    }

    #[test]
    fn nonsense_and_a_line_without_an_end_are_errors() {
        assert!(Lines::default().read::<Ask>(&b"{}\n"[..]).is_err());
        assert!(Lines::default().read::<Ask>(&b""[..]).is_err());
        let mut lines = Lines::default();
        assert!((0..1000).any(|_| lines.read::<Ask>(&[b'x'; 8192][..]).is_err()));
    }
}
