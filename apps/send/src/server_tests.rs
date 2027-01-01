//! With a client that talks to it over the network of the computer itself.

use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::{Job, Server};
use crate::page::Said;

const LONG: Duration = Duration::from_secs(60);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("plumora-send-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start(job: Job, long: Duration) -> Server {
    Server::start(job, Said::default(), Ipv4Addr::LOCALHOST, long, |_| true, || {}).unwrap()
}

fn connect(server: &Server) -> TcpStream {
    let stream = TcpStream::connect(server.place).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    stream
}

/// Its lines at the beginning, and what comes behind them.
fn ask(server: &Server, way: &str, rest: &str, more: &str, body: &[u8]) -> (String, Vec<u8>) {
    let mut stream = connect(server);
    let head = format!("{way} /{}{rest} HTTP/1.1\r\nHost: a\r\n{more}\r\n", server.shared.word);
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut all = Vec::new();
    stream.read_to_end(&mut all).unwrap();
    let at = all.windows(4).position(|four| four == b"\r\n\r\n").expect("an answer") + 4;
    (String::from_utf8(all[..at].to_vec()).unwrap(), all[at..].to_vec())
}

fn wait(is: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is() {
        assert!(begun.elapsed() < Duration::from_secs(20), "it takes too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn put(server: &Server, name: &str, body: &[u8]) -> String {
    ask(server, "PUT", &format!("?name={name}"), &format!("Content-Length: {}\r\n", body.len()), body).0
}

#[test]
fn a_phone_gets_the_files_that_were_chosen_and_nothing_else() {
    let folder = Folder::new("gives");
    let (one, other) = (folder.0.join("รูป 1.png"), folder.0.join("b.bin"));
    let large: Vec<u8> = (0..3_000_000_u32).map(|number| (number * 7) as u8).collect();
    fs::write(&one, "picture").unwrap();
    fs::write(&other, &large).unwrap();
    fs::write(folder.0.join("secret"), "no").unwrap();
    let server = start(Job::Gives(vec![(one, "รูป 1.png".into()), (other, "b.bin".into())]), LONG);
    let (head, page) = ask(&server, "GET", "", "", b"");
    let page = String::from_utf8(page).unwrap();
    assert!(head.starts_with("HTTP/1.1 200 ") && head.contains("default-src 'none'"), "{head}");
    assert!(page.contains("รูป 1.png") && page.contains("/1\""), "{page}");
    let (head, body) = ask(&server, "GET", "/0", "", b"");
    assert!(head.contains("filename*=UTF-8''%E0%B8%A3%E0%B8%B9%E0%B8%9B%201.png"), "{head}");
    assert!(head.contains("Content-Length: 7\r\n") && body == b"picture");
    assert!(!server.stand().is_over);
    let (head, body) = ask(&server, "HEAD", "/1", "", b"");
    assert!(head.contains("Content-Length: 3000000\r\n") && body.is_empty());
    for wrong in
        ["/2", "/-1", "/", "/../secret", "/0/../secret", "/%2e%2e/secret", "/secret", "/99999999999999999999999"]
    {
        let (head, body) = ask(&server, "GET", wrong, "", b"");
        let is_page = wrong == "/";
        assert_eq!(head.starts_with("HTTP/1.1 200 "), is_page, "{wrong}: {head}");
        assert!(is_page || body.is_empty());
    }
    assert!(ask(&server, "PUT", "?name=a", "Content-Length: 1\r\n", b"a").0.starts_with("HTTP/1.1 405 "));
    assert!(server.left() > Duration::from_secs(20));
    assert!(ask(&server, "GET", "/1", "", b"").1 == large);
    wait(|| server.stand().done.len() == 2);
    assert!(server.stand().runs.is_empty() && server.left() < Duration::from_secs(20));
}

#[test]
fn without_the_secret_word_there_is_nothing() {
    let server = start(Job::Gives(Vec::new()), LONG);
    let mut stream = connect(&server);
    stream.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    let mut all = String::new();
    stream.read_to_string(&mut all).unwrap();
    assert!(all.starts_with("HTTP/1.1 404 ") && all.ends_with("\r\n\r\n"), "{all}");
    let other = start(Job::Gives(Vec::new()), LONG);
    assert!(server.shared.word.len() == 26 && server.shared.word != other.shared.word);
}

#[test]
fn a_file_that_is_cut_off_does_not_count() {
    let folder = Folder::new("cut");
    let file = folder.0.join("large");
    fs::write(&file, vec![1; 40_000_000]).unwrap();
    let server = start(Job::Gives(vec![(file.clone(), "large".into())]), LONG);
    let mut stream = connect(&server);
    stream.write_all(format!("GET /{}/0 HTTP/1.1\r\n\r\n", server.shared.word).as_bytes()).unwrap();
    stream.read_exact(&mut [0; 100]).unwrap();
    drop(stream);
    wait(|| server.stand().failed.is_some());
    assert!(server.stand().done.is_empty());
    fs::remove_file(&file).unwrap();
    assert!(ask(&server, "GET", "/0", "", b"").0.starts_with("HTTP/1.1 404 "));
}

#[test]
fn files_of_a_phone_come_into_the_folder_and_replace_none() {
    let folder = Folder::new("takes");
    fs::write(folder.0.join("a.txt"), "old").unwrap();
    let server = start(Job::Takes(folder.0.clone()), LONG);
    assert!(ask(&server, "GET", "", "", b"").1.windows(10).any(|part| part == b"<input typ"));
    assert!(put(&server, "a.txt", b"new").starts_with("HTTP/1.1 201 "));
    assert!(put(&server, "..%2F..%2F.%E0%B8%81.txt", b"").starts_with("HTTP/1.1 201 "));
    let read = |name: &str| fs::read_to_string(folder.0.join(name)).unwrap();
    assert_eq!((read("a.txt"), read("a 2.txt"), read("ก.txt")), ("old".into(), "new".into(), String::new()));
    assert_eq!(server.stand().done, ["a 2.txt", "ก.txt"]);
    assert!(ask(&server, "PUT", "?name=b", "", b"").0.starts_with("HTTP/1.1 411 "));
    let huge = format!("Content-Length: {}\r\n", u64::MAX);
    assert!(ask(&server, "PUT", "?name=b", &huge, b"").0.starts_with("HTTP/1.1 507 "));
    assert!(ask(&server, "GET", "/a.txt", "", b"").0.starts_with("HTTP/1.1 404 "));
}

#[test]
fn a_file_that_does_not_come_whole_leaves_nothing() {
    let folder = Folder::new("half");
    let server = start(Job::Takes(folder.0.clone()), LONG);
    let half = || {
        let mut stream = connect(&server);
        let head = format!("PUT /{}?name=a HTTP/1.1\r\nContent-Length: 9\r\n\r\nhalf", server.shared.word);
        stream.write_all(head.as_bytes()).unwrap();
        stream
    };
    let there = || fs::read_dir(&folder.0).unwrap().count();
    let stream = half();
    wait(|| there() == 1);
    stream.shutdown(Shutdown::Both).unwrap();
    wait(|| there() == 0 && server.stand().failed.as_deref() == Some("a"));
    let _stream = half();
    wait(|| there() == 1);
    drop(server);
    assert_eq!(there(), 0, "it goes with the window");
}

#[test]
fn it_ends_by_itself_and_only_serves_those_who_are_near() {
    let server = start(Job::Gives(Vec::new()), Duration::from_millis(200));
    wait(|| server.stand().is_over);
    wait(|| TcpStream::connect(server.place).is_err());
    let far = Server::start(Job::Gives(Vec::new()), Said::default(), Ipv4Addr::LOCALHOST, LONG, |_| false, || {});
    let mut stream = connect(&far.unwrap());
    let _ = stream.write_all(b"GET / HTTP/1.1\r\n\r\n");
    assert!(!matches!(stream.read(&mut [0; 9]), Ok(1..)));
}

#[test]
fn nobody_takes_all_places() {
    let server = start(Job::Gives(Vec::new()), LONG);
    let all: Vec<_> = (0..super::MOST).map(|_| connect(&server)).collect();
    std::thread::sleep(Duration::from_millis(200));
    assert!(!matches!(connect(&server).read(&mut [0; 9]), Ok(1..)));
    drop(all);
    let is_free = || {
        let mut stream = connect(&server);
        let _ = stream.write_all(b"GET / HTTP/1.1\r\n\r\n");
        matches!(stream.read(&mut [0; 9]), Ok(1..))
    };
    wait(is_free);
}
