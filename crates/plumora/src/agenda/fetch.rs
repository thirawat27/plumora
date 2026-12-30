//! Calendars from the net: only addresses that the person has added, and only by HTTPS.

use super::ics::MOST_BYTES;
use crate::system::wires;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LONGEST: usize = 2000;

/// What somebody has typed or pasted, as an address that can be asked. `webcal` is only another name.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let (kind, rest) = text.split_once("://").unwrap_or(("https", text));
    if !["https", "webcal", "webcals"].iter().any(|known| kind.eq_ignore_ascii_case(known)) {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default().rsplit('@').next().unwrap_or_default();
    let is_plain = |c: u8| c.is_ascii_graphic() && !b"\"\\<>`{}|^".contains(&c);
    let is_address = host.contains(['.', ':']) || host == "localhost";
    (is_address && rest.len() < LONGEST && rest.bytes().all(is_plain)).then(|| format!("https://{rest}"))
}

/// Where a calendar comes from, for people: without the secret that many addresses have in them.
pub fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default().rsplit('@').next().unwrap_or_default()
}

/// Whether the way to the net costs something, as far as NetworkManager knows.
pub fn is_costly() -> bool {
    const NETWORK: wires::Service = [
        "org.freedesktop.NetworkManager",
        "/org/freedesktop/NetworkManager",
        "org.freedesktop.NetworkManager",
    ];
    let facts = wires::system_bus().and_then(|bus| wires::facts(bus, NETWORK));
    // 1 is yes, and 3 is a guess that it does.
    matches!(facts.and_then(|facts| wires::number(&facts, "Metered")), Some(1.0 | 3.0))
}

/// Where the word is by which a server knows again what it has given: with the same one it sends nothing.
pub fn mark_of(file: &Path) -> PathBuf {
    file.with_extension("etag")
}

/// Brings a calendar into a file, if there is a newer one.
pub fn fetch(address: &str, file: &Path) -> Result<()> {
    let (old, new) = (mark_of(file), file.with_extension("new"));
    let word = |path: &Path| -> Result<String> {
        let text = path.to_str().filter(|text| !text.contains(['"', '\\', '\n']));
        text.map(str::to_string).ok_or(ErrorKind::InvalidFilename.into())
    };
    // The address can be a secret, and everybody on the computer can read the words of a command.
    let mut words = format!(
        "url = \"{address}\"\nlocation\nmax-redirs = 5\nproto = \"=https\"\nproto-redir = \"=https\"\nfail\nsilent\n\
         compressed\ngloboff\nconnect-timeout = 15\nmax-time = 90\nmax-filesize = {MOST_BYTES}\n\
         user-agent = \"Plumora\"\nwrite-out = \"%{{stderr}}%{{http_code}}\"\netag-save = \"{}\"\n",
        word(&new)?
    );
    if file.exists() && old.exists() {
        words += &format!("etag-compare = \"{}\"\n", word(&old)?);
    }
    let brought = ask(&words).and_then(|(status, body)| {
        if status != "304" {
            keep_calendar(file, &body)?;
            // Only now: what was kept and what the server means have to be the same.
            std::fs::rename(&new, &old).or_else(|_| std::fs::remove_file(&old)).unwrap_or_default();
        }
        // It is as new as now, also when nothing in it has changed.
        std::fs::File::options().append(true).open(file)?.set_modified(std::time::SystemTime::now())
    });
    _ = std::fs::remove_file(&new);
    brought
}

/// Asks a server with these settings of `curl`: what it says about the answer, such as its number, and the answer.
pub(super) fn ask(words: &str) -> Result<(String, Vec<u8>)> {
    let mut curl = Command::new("curl")
        .args(["--disable", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let written = curl.stdin.take().map_or(Ok(()), |mut stdin| stdin.write_all(words.as_bytes()));
    let mut body = Vec::new();
    if let Some(stdout) = curl.stdout.take() {
        stdout.take(MOST_BYTES as u64 + 1).read_to_end(&mut body)?;
    }
    if body.len() > MOST_BYTES {
        _ = curl.kill();
    }
    let end = curl.wait_with_output()?;
    let said = String::from_utf8_lossy(&end.stderr).trim().to_string();
    if !end.status.success() || body.len() > MOST_BYTES {
        // Only the number: an address can come behind it, and that can be a secret.
        let number = said.split(' ').next().unwrap_or_default();
        return Err(Error::other(format!("curl ends with {} and {number}", end.status)));
    }
    written?;
    Ok((said, body))
}

fn keep_calendar(file: &Path, body: &[u8]) -> Result<()> {
    // The page on which one logs in is an answer too.
    let is_calendar = |line: &[u8]| line.trim_ascii().eq_ignore_ascii_case(b"BEGIN:VCALENDAR");
    let start = body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body);
    if !start.split(|c| *c == b'\n').take(5).any(is_calendar) {
        return Err(Error::new(ErrorKind::InvalidData, "this is no calendar"));
    }
    undora_shared::files::write_whole(file, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_safe_address_is_asked() {
        assert_eq!(address(" webcal://a.example/b.ics?x=1 ").as_deref(), Some("https://a.example/b.ics?x=1"));
        assert_eq!(address("a.example/b").as_deref(), Some("https://a.example/b"));
        for odd in [
            "",
            "http://a.example/b",
            "file:///etc/passwd",
            "https://",
            "https:///x",
            "nonsense",
            "https://a.example/\"\noutput = \"/x",
            "https://a.example/a b",
            "https://a.example/\\",
            "-o/x",
            "https://a.example/ก",
        ] {
            assert_eq!(address(odd), None, "{odd:?}");
        }
        assert_eq!(address(&format!("https://a.example/{}", "x".repeat(3000))), None);
        assert_eq!(host("https://me:secret@a.example:8443/private-key/basic.ics"), "a.example:8443");
    }
}
