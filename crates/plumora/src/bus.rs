//! Shows a message on the bus of the session. The commands for the bus take its text as one of their words,
//! which everybody on the computer can read.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::time::Duration;

/// A message for the program that shows them. With the number of an earlier one it takes its place.
#[derive(Default)]
pub struct Notice<'a> {
    pub program: &'a str,
    pub replaces: u32,
    pub icon: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    /// The short name of every button and what stands on it.
    pub actions: Vec<(&'a str, &'a str)>,
    pub urgency: u8,
    pub category: &'a str,
    /// The name of the file of the program.
    pub entry: &'a str,
    /// Whether it stays until somebody closes it.
    pub stays: bool,
    /// How long it stays else. 0 is as usual.
    pub seconds: i32,
    /// Whether something else makes the sound.
    pub is_silent: bool,
}

impl Notice<'_> {
    /// In thousandths of a second, as the bus counts.
    pub fn time(&self) -> i32 {
        if !self.stays && self.seconds == 0 { -1 } else { self.seconds * 1000 }
    }
}

pub fn show(notice: &Notice) -> Result<()> {
    let mut bus = connect()?;
    bus.set_read_timeout(Some(Duration::from_secs(2)))?;
    // A user who is no number of the system could not have opened it.
    let user: String =
        rustix::process::getuid().as_raw().to_string().bytes().map(|digit| format!("{digit:02x}")).collect();
    bus.write_all(format!("\0AUTH EXTERNAL {user}\r\n").as_bytes())?;
    let mut line = Vec::new();
    while !line.ends_with(b"\r\n") {
        let mut byte = [0];
        bus.read_exact(&mut byte)?;
        line.push(byte[0]);
    }
    if !line.starts_with(b"OK ") {
        return Err(Error::new(ErrorKind::PermissionDenied, "the bus does not take us"));
    }
    bus.write_all(b"BEGIN\r\n")?;
    bus.write_all(&call(1, ["/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello"], None))?;
    answer(&mut bus)?;
    let place = ["/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify"];
    bus.write_all(&call(2, place, Some(("susssasa{sv}i", &body(notice)))))?;
    answer(&mut bus)
}

fn connect() -> Result<UnixStream> {
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| {
        format!("unix:path={}/bus", std::env::var("XDG_RUNTIME_DIR").unwrap_or_default())
    });
    for part in address.split(';').filter_map(|address| address.strip_prefix("unix:")) {
        let value = |key: &str| part.split(',').find_map(|part| part.strip_prefix(key));
        if let Some(path) = value("path=") {
            return UnixStream::connect(path);
        }
        if let Some(name) = value("abstract=") {
            return UnixStream::connect_addr(&SocketAddr::from_abstract_name(name)?);
        }
    }
    Err(Error::new(ErrorKind::Unsupported, format!("the bus is somewhere else: {address}")))
}

/// Waits for the answer to a call. The bus also tells other things.
fn answer(bus: &mut UnixStream) -> Result<()> {
    loop {
        let mut head = [0; 16];
        bus.read_exact(&mut head)?;
        let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        // We have asked with the small end first, but the bus passes on what others have written.
        let turned = |number: u32| if head[0] == b'l' { number } else { number.swap_bytes() };
        let rest = u64::from(turned(number(12))).next_multiple_of(8) + u64::from(turned(number(4)));
        let mut text = Vec::new();
        if Read::take(&mut *bus, rest).read_to_end(&mut text)? as u64 != rest {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        match head[1] {
            2 => return Ok(()),
            3 => return Err(Error::other(String::from_utf8_lossy(&text).into_owned())),
            _ => {}
        }
    }
}

/// Fills up to where a value of this size may begin.
fn align(bytes: &mut Vec<u8>, size: usize) {
    bytes.resize(bytes.len().next_multiple_of(size), 0);
}

fn number(bytes: &mut Vec<u8>, number: u32) {
    align(bytes, 4);
    bytes.extend(number.to_le_bytes());
}

fn text(bytes: &mut Vec<u8>, text: &str) {
    number(bytes, text.len() as u32);
    bytes.extend(text.as_bytes());
    bytes.push(0);
}

/// The kind of a value, or of several.
fn kind(bytes: &mut Vec<u8>, kind: &str) {
    bytes.push(kind.len() as u8);
    bytes.extend(kind.as_bytes());
    bytes.push(0);
}

/// A list whose items begin at multiples of `size`. Its length does not count the space before the first.
fn list(bytes: &mut Vec<u8>, size: usize, fill: impl FnOnce(&mut Vec<u8>)) {
    number(bytes, 0);
    let place = bytes.len();
    align(bytes, size);
    let start = bytes.len();
    fill(bytes);
    let length = (bytes.len() - start) as u32;
    bytes[place - 4..place].copy_from_slice(&length.to_le_bytes());
}

/// A call of a method: the path, the name, which is also the one of the interface, and the method.
fn call(serial: u32, [path, name, method]: [&str; 3], body: Option<(&str, &[u8])>) -> Vec<u8> {
    let (kinds, body) = body.unwrap_or_default();
    let mut bytes = vec![b'l', 1, 0, 1];
    number(&mut bytes, body.len() as u32);
    number(&mut bytes, serial);
    list(&mut bytes, 8, |bytes| {
        for (field, sort, value) in [(1, "o", path), (2, "s", name), (3, "s", method), (6, "s", name)] {
            align(bytes, 8);
            bytes.push(field);
            kind(bytes, sort);
            text(bytes, value);
        }
        if !kinds.is_empty() {
            align(bytes, 8);
            bytes.push(8);
            kind(bytes, "g");
            kind(bytes, kinds);
        }
    });
    align(&mut bytes, 8);
    bytes.extend(body);
    bytes
}

fn body(notice: &Notice) -> Vec<u8> {
    let mut bytes = Vec::new();
    text(&mut bytes, notice.program);
    number(&mut bytes, notice.replaces);
    [notice.icon, notice.title, notice.text].iter().for_each(|part| text(&mut bytes, part));
    list(&mut bytes, 4, |bytes| {
        notice.actions.iter().flat_map(|(key, name)| [key, name]).for_each(|part| text(bytes, part));
    });
    list(&mut bytes, 8, |bytes| {
        text(bytes, "urgency");
        kind(bytes, "y");
        bytes.push(notice.urgency);
        if notice.is_silent {
            align(bytes, 8);
            text(bytes, "suppress-sound");
            kind(bytes, "b");
            number(bytes, 1);
        }
        for (key, value) in [("category", notice.category), ("desktop-entry", notice.entry)] {
            if !value.is_empty() {
                align(bytes, 8);
                text(bytes, key);
                kind(bytes, "s");
                text(bytes, value);
            }
        }
    });
    number(&mut bytes, notice.time().cast_unsigned());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_begin_where_the_bus_expects_them() {
        let notice =
            Notice { program: "a", replaces: 7, title: "ก", urgency: 2, stays: true, ..Notice::default() };
        let expected: &[&[u8]] = &[
            b"\x01\0\0\0a\0\0\0",
            b"\x07\0\0\0",
            b"\0\0\0\0\0\0\0\0",
            b"\x03\0\0\0\xe0\xb8\x81\0",
            b"\0\0\0\0\0\0\0\0",
            // No buttons, and the only hint, which begins at a multiple of eight.
            b"\0\0\0\0",
            b"\x10\0\0\0\0\0\0\0",
            b"\x07\0\0\0urgency\0\x01y\0\x02",
            b"\0\0\0\0",
        ];
        assert_eq!(body(&notice), expected.concat());
        let hello = call(1, ["/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello"], None);
        assert_eq!((hello.len() % 8, &hello[..12]), (0, &b"l\x01\0\x01\0\0\0\0\x01\0\0\0"[..]));
        assert_eq!(&hello[16..24], b"\x01\x01o\0\x15\0\0\0");
    }
}
