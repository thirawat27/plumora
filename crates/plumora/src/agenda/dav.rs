//! Speaks to a server for calendars (RFC 4791): one question with `curl`, and what is in its answer.

use super::ics::MOST_BYTES;
use std::io::{Error, Read, Result, Write};
use std::process::{Command, Stdio};

const MOST_ANSWERS: usize = 20_000;
const LONGEST: usize = 2000;

/// Who asks. The password is only in the memory.
#[derive(Clone)]
pub struct Key {
    pub name: String,
    pub password: String,
}

pub struct Answer {
    pub status: u16,
    /// Where it came from at last.
    pub address: String,
    pub body: Vec<u8>,
}

/// A text in the settings of `curl`, which reads them from its input: everybody on the computer can read the words
/// of a command.
fn quoted(text: &str) -> String {
    let mut quoted = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' | '\\' => quoted.extend(['\\', letter]),
            '\n' => quoted += "\\n",
            '\r' => quoted += "\\r",
            '\t' => quoted += "\\t",
            letter => quoted.push(letter),
        }
    }
    quoted + "\""
}

pub fn ask(key: &Key, method: &str, address: &str, heads: &[&str], body: Option<&str>) -> Result<Answer> {
    let is_odd = heads.iter().any(|head| head.contains(char::is_control))
        || body.is_some_and(|body| body.contains('\0'));
    if !is_address(address) || is_odd {
        return Err(Error::other("this is no address"));
    }
    // One that leads somewhere else does not get the password there. A change does not go on to another address.
    let mut words = format!(
        "url = {}\nrequest = {method}\nuser = {}\nanyauth\nproto = \"=https\"\nproto-redir = \"=https\"\nsilent\n\
         compressed\ngloboff\npath-as-is\nconnect-timeout = 15\nmax-time = 90\nmax-filesize = {MOST_BYTES}\n\
         user-agent = \"Plumora\"\nwrite-out = \"%{{stderr}}%{{http_code}} %{{url_effective}}\"\n",
        quoted(address),
        quoted(&format!("{}:{}", key.name, key.password)),
    );
    if method != "PUT" {
        // The question goes along to the new address, also what is in it.
        words += "location\nmax-redirs = 5\npost301\npost302\npost303\n";
    }
    for head in heads {
        words += &format!("header = {}\n", quoted(head));
    }
    if let Some(body) = body {
        // With this one an `@` at the start is no name of a file.
        words += &format!("data-raw = {}\n", quoted(body));
    }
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
    if !end.status.success() || body.len() > MOST_BYTES {
        return Err(Error::other(format!("curl ends with {}", end.status)));
    }
    written?;
    let said = String::from_utf8_lossy(&end.stderr);
    let (status, address) = said.trim().split_once(' ').ok_or_else(|| Error::other("curl says nothing"))?;
    let status = status.parse().map_err(Error::other)?;
    Ok(Answer { status, address: address.to_string(), body })
}

/// Only by HTTPS, and with nothing in it that means something else to somebody.
pub fn is_address(text: &str) -> bool {
    let is_plain = |c: u8| c.is_ascii_graphic() && !b"\"\\<>`{}|^".contains(&c);
    let host =
        text.strip_prefix("https://").map(|rest| rest.split(['/', '?', '#']).next().unwrap_or_default());
    // A name before the host would be another one than that of the person.
    host.is_some_and(|host| !host.is_empty() && !host.contains('@'))
        && text.len() < LONGEST
        && text.bytes().all(is_plain)
}

/// What a server names in an answer from an address, as a whole address.
pub fn join(address: &str, href: &str) -> Option<String> {
    let href = href.trim();
    let host = address.strip_prefix("https://")?.split('/').next()?;
    let whole = if href.starts_with("https://") {
        href.to_string()
    } else if href.starts_with('/') && !href.starts_with("//") {
        format!("https://{host}{href}")
    } else {
        return None;
    };
    is_address(&whole).then_some(whole)
}

/// A part of an answer: its name without what stands before the colon, its text and its parts.
#[derive(Debug, Default)]
pub struct Node {
    pub name: String,
    pub text: String,
    pub about: String,
    pub parts: Vec<Node>,
}

impl Node {
    pub fn find(&self, name: &str) -> Option<&Self> {
        self.parts.iter().find_map(|part| if part.name == name { Some(part) } else { part.find(name) })
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.parts.iter().filter(move |part| part.name == name)
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// The address in a part, such as `<current-user-principal><href>…`.
    pub fn address(&self, name: &str) -> Option<&str> {
        Some(self.find(name)?.find("href")?.text.trim())
    }
}

/// Reads an answer. It needs no more than names, texts and what is in what; other than in a real reader an entity
/// that somebody has thought up stays as it is, so that none can become large.
pub fn read(body: &[u8]) -> Option<Node> {
    let text = std::str::from_utf8(body).ok()?;
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (mut open, mut count) = (vec![Node::default()], 0);
    while let Some(start) = rest.find('<') {
        open.last_mut()?.text += &plain(&rest[..start]);
        rest = &rest[start..];
        if let Some(after) = rest.strip_prefix("<![CDATA[") {
            let end = after.find("]]>")?;
            open.last_mut()?.text += &after[..end];
            rest = &after[end + 3..];
            continue;
        }
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = &after[after.find("-->")? + 3..];
            continue;
        }
        let end = rest.find('>')?;
        let tag = &rest[1..end];
        rest = &rest[end + 1..];
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            let done = open.pop()?;
            if done.name != short(name) {
                return None;
            }
            open.last_mut()?.parts.push(done);
            continue;
        }
        let (tag, is_empty) = tag.strip_suffix('/').map_or((tag, false), |tag| (tag, true));
        let (name, about) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let node = Node { name: short(name), about: about.to_string(), ..Default::default() };
        count += 1;
        if count > MOST_ANSWERS * 20 || open.len() > 40 {
            return None;
        }
        if is_empty { open.last_mut()?.parts.push(node) } else { open.push(node) }
    }
    let root = open.pop()?;
    open.is_empty().then_some(root)
}

fn short(name: &str) -> String {
    name.trim().rsplit(':').next().unwrap_or_default().to_ascii_lowercase()
}

/// Such as `&#x10FFFF;`, with a little more.
const LONGEST_SIGN: usize = 12;

fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        plain += &rest[..start];
        rest = &rest[start..];
        // No sign is longer. Looking further each time would take a day for a long text of these.
        let end = rest.bytes().take(LONGEST_SIGN).position(|letter| letter == b';');
        let letter = end.and_then(|end| match &rest[1..end] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            number => {
                let number = number.strip_prefix('#')?;
                let hex = number.strip_prefix(['x', 'X']).map(|hex| u32::from_str_radix(hex, 16));
                char::from_u32(hex.unwrap_or_else(|| number.parse()).ok()?)
            }
        });
        match (letter, end) {
            (Some(letter), Some(end)) => {
                plain.push(letter);
                rest = &rest[end + 1..];
            }
            _ => {
                plain.push('&');
                rest = &rest[1..];
            }
        }
    }
    plain + rest
}

/// What an answer about several things says about each: its address there, and what was found of it.
pub fn answers(root: &Node) -> Vec<(&str, Vec<&Node>)> {
    let Some(all) = root.all("multistatus").next() else { return Vec::new() };
    let is_found = |part: &&Node| part.find("status").is_none_or(|status| status.text.contains(" 200"));
    all.all("response")
        .take(MOST_ANSWERS)
        .filter_map(|answer| {
            let href = answer.all("href").next()?.text.trim();
            let found = answer.all("propstat").filter(is_found).flat_map(|part| part.all("prop")).collect();
            Some((href, found))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_read() {
        let text = b"<?xml version=\"1.0\"?>\n<d:multistatus xmlns:d=\"DAV:\"><!-- <x> --><d:response>\
            <d:href>/a%20b/1.ics</d:href><d:propstat><d:prop><d:getetag>&quot;e&amp;1&quot;</d:getetag>\
            <C:calendar-data><![CDATA[BEGIN:<X>]]>&#13;&#x41;&own;</C:calendar-data><d:none/></d:prop>\
            <d:status>HTTP/1.1 200 OK</d:status></d:propstat><d:propstat><d:prop><d:owner/></d:prop>\
            <d:status>HTTP/1.1 404 Not Found</d:status></d:propstat></d:response></d:multistatus>";
        let root = read(text).unwrap();
        let all = answers(&root);
        assert_eq!((all.len(), all[0].0, all[0].1.len()), (1, "/a%20b/1.ics", 1));
        let prop = all[0].1[0];
        assert_eq!(prop.find("getetag").unwrap().text, "\"e&1\"");
        assert_eq!(prop.find("calendar-data").unwrap().text, "BEGIN:<X>\rA&own;");
        assert!(prop.has("none") && !prop.has("owner"));
    }

    #[test]
    fn a_broken_answer_is_none() {
        for odd in ["<a><b></a></b>", "<a", "<a>", "</a>", "<![CDATA[", "<!-- "] {
            assert!(read(odd.as_bytes()).is_none(), "{odd}");
        }
        assert!(read("<a>".repeat(100_000).as_bytes()).is_none());
        assert!(read(b"\xff").is_none());
        assert!(answers(&read(b"<html><p>Log in</p></html>").unwrap()).is_empty());
    }

    #[test]
    fn a_server_cannot_lead_out_of_the_web() {
        let from = "https://a.example:8443/dav/";
        assert_eq!(join(from, "/me/work/").as_deref(), Some("https://a.example:8443/me/work/"));
        assert_eq!(join(from, "https://b.example/x").as_deref(), Some("https://b.example/x"));
        for odd in ["http://a.example/", "//b.example/", "file:///etc/passwd", "x", "/a b", "/\"\noutput=x"] {
            assert_eq!(join(from, odd), None, "{odd}");
        }
        assert!(!is_address("https://me:secret@a.example/"));
        assert_eq!(quoted("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }

    #[test]
    fn signs_without_an_end_take_no_time() {
        let since = std::time::Instant::now();
        let odd = "&".repeat(1 << 20);
        assert_eq!(plain(&odd), odd);
        assert_eq!(plain("a &amp; b &lt;&toolongtobeasign; ก&ก;"), "a & b <&toolongtobeasign; ก&ก;");
        assert!(since.elapsed().as_secs() < 10, "{:?}", since.elapsed());
    }
}
