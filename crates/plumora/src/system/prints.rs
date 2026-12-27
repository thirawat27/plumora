//! What is printed now, and what a printer needs: the questions of CUPS, over its socket on this computer.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

const SOCKET: &str = "/run/cups/cups.sock";
/// No answer about the jobs of one person is larger.
const MOST: u64 = 1 << 20;
/// So many jobs are shown at most.
const MOST_JOBS: usize = 50;

/// The signals that the dbus notifier of CUPS sends, for `wires::listen_to`.
pub const NEWS: &str = "type='signal',interface='org.cups.cupsd.Notifier'";
pub const INTERFACE: &str = "org.cups.cupsd.Notifier";

/// Marks what this desktop has asked to hear, so that the next session does not ask twice.
const OURS: &str = "plumora";

mod op {
    pub const CANCEL_JOB: u16 = 0x0008;
    pub const GET_JOBS: u16 = 0x000A;
    pub const CREATE_SUBSCRIPTION: u16 = 0x0016;
    pub const GET_SUBSCRIPTIONS: u16 = 0x0019;
    pub const CANCEL_SUBSCRIPTION: u16 = 0x001B;
    pub const GET_PRINTERS: u16 = 0x4002;
}

mod tag {
    pub const OPERATION: u8 = 0x01;
    pub const END: u8 = 0x03;
    pub const SUBSCRIPTION: u8 = 0x06;
    pub const INTEGER: u8 = 0x21;
    pub const BOOLEAN: u8 = 0x22;
    pub const ENUM: u8 = 0x23;
    pub const BYTES: u8 = 0x30;
    pub const NAME: u8 = 0x42;
    pub const KEYWORD: u8 = 0x44;
    pub const URI: u8 = 0x45;
    pub const CHARSET: u8 = 0x47;
    pub const LANGUAGE: u8 = 0x48;
}

/// What a printer needs, the most urgent first.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Need {
    Paper,
    Jam,
    Ink,
    Cover,
    /// It does not answer.
    Away,
    /// Something else, for which only the printer has a name.
    Help,
    Paused,
    /// It still prints, but not for long.
    InkSoon,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    pub number: i32,
    pub name: String,
    pub printer: String,
    /// Whether it is on the paper now, or waits for another one.
    pub is_printing: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printer {
    pub name: String,
    pub need: Option<Need>,
    /// How full the emptiest of its inks is, in percent.
    pub ink: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prints {
    pub jobs: Vec<Job>,
    pub printers: Vec<Printer>,
}

impl Prints {
    pub fn printer_of(&self, job: &Job) -> Option<&Printer> {
        self.printers.iter().find(|printer| printer.name == job.printer)
    }

    /// What keeps the first of the jobs from the paper.
    pub fn need(&self) -> Option<Need> {
        self.jobs.iter().filter_map(|job| self.printer_of(job)?.need).min()
    }
}

pub fn is_there() -> bool {
    Path::new(SOCKET).exists()
}

/// The jobs of this person, and all printers. `None` if nothing answers.
pub fn prints() -> Option<Prints> {
    if !is_there() {
        return None;
    }
    let wanted = ["job-id", "job-name", "job-state", "job-printer-uri"];
    let mut words = question(op::GET_JOBS);
    put(&mut words, tag::URI, "printer-uri", b"ipp://localhost/");
    put(&mut words, tag::NAME, "requesting-user-name", user().as_bytes());
    put(&mut words, tag::BOOLEAN, "my-jobs", &[1]);
    put_all(&mut words, tag::KEYWORD, "requested-attributes", &wanted);
    let jobs = ask("/", words).ok()?;
    // Without a job nobody has to know how the printers are.
    if jobs.iter().all(|group| group.number("job-id").is_none()) {
        return Some(Prints::default());
    }
    let wanted = ["printer-name", "printer-state", "printer-state-reasons", "marker-levels"];
    let mut words = question(op::GET_PRINTERS);
    put_all(&mut words, tag::KEYWORD, "requested-attributes", &wanted);
    let printers = ask("/", words).unwrap_or_default();
    Some(Prints {
        jobs: jobs.iter().filter_map(job_of).take(MOST_JOBS).collect(),
        printers: printers.iter().filter_map(printer_of).collect(),
    })
}

pub fn cancel(number: i32) -> Result<()> {
    let mut words = question(op::CANCEL_JOB);
    put(&mut words, tag::URI, "job-uri", format!("ipp://localhost/jobs/{number}").as_bytes());
    put(&mut words, tag::NAME, "requesting-user-name", user().as_bytes());
    ask("/jobs/", words).map(|_| ())
}

/// Asks CUPS to say on the bus of the system when something changes. Nobody has to look again and again then.
pub fn listen() -> Result<()> {
    let mut words = question(op::GET_SUBSCRIPTIONS);
    put(&mut words, tag::URI, "printer-uri", b"ipp://localhost/");
    put(&mut words, tag::NAME, "requesting-user-name", user().as_bytes());
    put(&mut words, tag::BOOLEAN, "my-subscriptions", &[1]);
    let wanted = ["notify-subscription-id", "notify-user-data"];
    put_all(&mut words, tag::KEYWORD, "requested-attributes", &wanted);
    // Without one CUPS says that it has found none.
    for old in ask("/", words).unwrap_or_default() {
        if old.text("notify-user-data").as_deref() == Some(OURS)
            && let Some(number) = old.number("notify-subscription-id")
        {
            let mut words = question(op::CANCEL_SUBSCRIPTION);
            put(&mut words, tag::URI, "printer-uri", b"ipp://localhost/");
            put(&mut words, tag::INTEGER, "notify-subscription-id", &number.to_be_bytes());
            put(&mut words, tag::NAME, "requesting-user-name", user().as_bytes());
            _ = ask("/", words);
        }
    }
    let events = ["job-created", "job-completed", "job-state-changed", "printer-state-changed"];
    let mut words = question(op::CREATE_SUBSCRIPTION);
    put(&mut words, tag::URI, "printer-uri", b"ipp://localhost/");
    put(&mut words, tag::NAME, "requesting-user-name", user().as_bytes());
    words.push(tag::SUBSCRIPTION);
    put_all(&mut words, tag::KEYWORD, "notify-events", &events);
    put(&mut words, tag::URI, "notify-recipient-uri", b"dbus://");
    put(&mut words, tag::BYTES, "notify-user-data", OURS.as_bytes());
    // It ends when the next session asks anew.
    put(&mut words, tag::INTEGER, "notify-lease-duration", &0_i32.to_be_bytes());
    ask("/", words).map(|_| ())
}

fn user() -> String {
    std::env::var("USER").unwrap_or_default()
}

fn job_of(group: &Group) -> Option<Job> {
    const PRINTING: i32 = 5;
    let printer = group.text("job-printer-uri").unwrap_or_default();
    let name = group.text("job-name").unwrap_or_default();
    Some(Job {
        number: group.number("job-id").filter(|number| *number > 0)?,
        name: name.chars().filter(|c| !c.is_control()).take(200).collect(),
        printer: printer.rsplit('/').next().unwrap_or_default().to_string(),
        is_printing: group.number("job-state") == Some(PRINTING),
    })
}

fn printer_of(group: &Group) -> Option<Printer> {
    const STOPPED: i32 = 5;
    let reasons = group.texts("printer-state-reasons");
    let need = reasons.iter().filter_map(|reason| need_of(reason)).min();
    let is_stopped = group.number("printer-state") == Some(STOPPED);
    // Below 0 is one that does not know.
    let levels = group.numbers("marker-levels").into_iter().filter(|level| (0..=100).contains(level));
    Some(Printer {
        name: group.text("printer-name")?,
        need: need.or(is_stopped.then_some(Need::Paused)),
        ink: levels.min().map(|level| level as u32),
    })
}

/// The words of RFC 8011, and of the drivers of CUPS, which add how bad it is at the end.
fn need_of(reason: &str) -> Option<Need> {
    let is_report = reason.ends_with("-report");
    let word =
        ["-error", "-warning", "-report"].iter().find_map(|end| reason.strip_suffix(end)).unwrap_or(reason);
    Some(match word {
        "media-empty" | "media-needed" | "input-tray-missing" => Need::Paper,
        "media-jam" => Need::Jam,
        "toner-empty" | "marker-supply-empty" | "developer-empty" | "cartridge-missing" => Need::Ink,
        "cover-open" | "door-open" | "interlock-open" => Need::Cover,
        "offline" | "connecting-to-device" | "timed-out" | "shutdown" => Need::Away,
        "paused" | "moving-to-paused" => Need::Paused,
        "toner-low" | "marker-supply-low" | "developer-low" => Need::InkSoon,
        _ if reason.ends_with("-error") && !is_report => Need::Help,
        _ => return None,
    })
}

/// The start of every question: the version, what it is, its number, and the language.
fn question(operation: u16) -> Vec<u8> {
    let mut words = vec![2, 0];
    words.extend(operation.to_be_bytes());
    words.extend(1_u32.to_be_bytes());
    words.push(tag::OPERATION);
    put(&mut words, tag::CHARSET, "attributes-charset", b"utf-8");
    put(&mut words, tag::LANGUAGE, "attributes-natural-language", b"en");
    words
}

fn put(words: &mut Vec<u8>, kind: u8, name: &str, value: &[u8]) {
    words.push(kind);
    for part in [name.as_bytes(), value] {
        // Every value here is a few words of ours, or the name of the person.
        words.extend((part.len() as u16).to_be_bytes());
        words.extend(part);
    }
}

/// Several values have the name only once.
fn put_all(words: &mut Vec<u8>, kind: u8, name: &str, values: &[&str]) {
    for (index, value) in values.iter().enumerate() {
        put(words, kind, if index == 0 { name } else { "" }, value.as_bytes());
    }
}

/// One job, printer or subscription, with everything that the answer says about it.
#[derive(Default)]
struct Group(Vec<(String, u8, Vec<u8>)>);

impl Group {
    fn values(&self, name: &str) -> impl Iterator<Item = &(String, u8, Vec<u8>)> {
        self.0.iter().filter(move |(known, ..)| known == name)
    }

    fn numbers(&self, name: &str) -> Vec<i32> {
        let is_number = |kind: u8| matches!(kind, tag::INTEGER | tag::ENUM);
        let values = self.values(name).filter(|(_, kind, _)| is_number(*kind));
        values.filter_map(|(.., value)| Some(i32::from_be_bytes(value[..].try_into().ok()?))).collect()
    }

    fn number(&self, name: &str) -> Option<i32> {
        self.numbers(name).first().copied()
    }

    fn texts(&self, name: &str) -> Vec<String> {
        self.values(name).map(|(.., value)| String::from_utf8_lossy(value).into_owned()).collect()
    }

    fn text(&self, name: &str) -> Option<String> {
        self.texts(name).into_iter().next()
    }
}

/// Sends a question, and once more with the name of the person if CUPS wants to know who it is. The socket
/// tells it whether that is true.
fn ask(place: &str, mut words: Vec<u8>) -> Result<Vec<Group>> {
    words.push(tag::END);
    let (mut status, mut answer) = post(place, &words, "")?;
    if status == 401 {
        let name = user();
        if !name.contains(|c: char| c.is_control()) {
            (status, answer) = post(place, &words, &format!("Authorization: PeerCred {name}\r\n"))?;
        }
    }
    if status != 200 {
        return Err(Error::other(format!("CUPS answers with {status}")));
    }
    let (state, groups) = read_answer(&answer).ok_or(ErrorKind::InvalidData)?;
    // Up to 0x00ff it has done what it was asked for.
    if state > 0xff { Err(Error::other(format!("CUPS says {state:#06x}"))) } else { Ok(groups) }
}

fn post(place: &str, words: &[u8], more: &str) -> Result<(u16, Vec<u8>)> {
    let mut socket = UnixStream::connect(SOCKET)?;
    socket.set_read_timeout(Some(Duration::from_secs(10)))?;
    socket.set_write_timeout(Some(Duration::from_secs(10)))?;
    let head = format!(
        "POST {place} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\n\
         Connection: close\r\n{more}\r\n",
        words.len()
    );
    socket.write_all(head.as_bytes())?;
    socket.write_all(words)?;
    read_http(&mut std::io::BufReader::new(socket))
}

/// The number of an answer of a web server, and what it says.
fn read_http(from: &mut impl std::io::BufRead) -> Result<(u16, Vec<u8>)> {
    let line = |from: &mut dyn std::io::BufRead| {
        let mut line = Vec::new();
        std::io::BufRead::read_until(&mut Read::take(from, 8192), b'\n', &mut line)?;
        Ok::<_, Error>(String::from_utf8_lossy(&line).trim_end().to_string())
    };
    loop {
        let first = line(from)?;
        let status = first.split(' ').nth(1).and_then(|word| word.parse::<u16>().ok());
        let status = status.filter(|_| first.starts_with("HTTP/")).ok_or(ErrorKind::InvalidData)?;
        let (mut length, mut has_parts) = (None, false);
        for _ in 0..100 {
            let line = line(from)?.to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            let Some((name, value)) = line.split_once(':') else { continue };
            match name {
                "content-length" => length = value.trim().parse::<u64>().ok(),
                "transfer-encoding" => has_parts = value.trim() == "chunked",
                _ => {}
            }
        }
        // It is only ready to hear more.
        if status == 100 {
            continue;
        }
        let mut body = Vec::new();
        if has_parts {
            loop {
                let size = line(from)?;
                let size = u64::from_str_radix(size.split(';').next().unwrap_or_default().trim(), 16);
                let size = size.map_err(|_| ErrorKind::InvalidData)?;
                if size == 0 {
                    break;
                }
                if size > MOST - body.len() as u64 {
                    return Err(ErrorKind::FileTooLarge.into());
                }
                Read::take(&mut *from, size).read_to_end(&mut body)?;
                line(from)?;
            }
        } else {
            Read::take(&mut *from, length.unwrap_or(MOST).min(MOST)).read_to_end(&mut body)?;
        }
        return Ok((status, body));
    }
}

/// Reads the answer: what became of the question, and its groups. One that ends too early is none.
fn read_answer(words: &[u8]) -> Option<(u16, Vec<Group>)> {
    let state = u16::from_be_bytes(words.get(2..4)?.try_into().ok()?);
    let mut rest = words.get(8..)?;
    let mut groups: Vec<Group> = Vec::new();
    let mut name = String::new();
    loop {
        let (kind, after) = rest.split_first()?;
        rest = after;
        match *kind {
            tag::END => return Some((state, groups)),
            0..=0x0F => groups.push(Group::default()),
            kind => {
                let mut part = || {
                    let (length, after) = rest.split_first_chunk::<2>()?;
                    let (part, after) = after.split_at_checked(usize::from(u16::from_be_bytes(*length)))?;
                    rest = after;
                    Some(part)
                };
                let (new, value) = (part()?, part()?);
                if !new.is_empty() {
                    name = String::from_utf8_lossy(new).into_owned();
                }
                groups.last_mut()?.0.push((name.clone(), kind, value.to_vec()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(groups: &[&[(u8, &str, &[u8])]]) -> Vec<u8> {
        let mut words = vec![2, 0, 0, 0, 0, 0, 0, 1];
        for group in groups {
            words.push(0x02);
            group.iter().for_each(|(kind, name, value)| put(&mut words, *kind, name, value));
        }
        words.push(tag::END);
        words
    }

    #[test]
    fn jobs_and_printers_are_read() {
        let words = answer(&[
            &[
                (tag::INTEGER, "job-id", &7_i32.to_be_bytes()),
                (tag::NAME, "job-name", "งบ.pdf\u{7}".as_bytes()),
                (tag::ENUM, "job-state", &5_i32.to_be_bytes()),
                (tag::URI, "job-printer-uri", b"ipp://localhost/printers/Office"),
            ],
            &[(tag::NAME, "job-name", b"one without a number")],
        ]);
        let (state, groups) = read_answer(&words).unwrap();
        assert_eq!((state, groups.len()), (0, 2));
        let jobs: Vec<Job> = groups.iter().filter_map(job_of).collect();
        let job =
            Job {
                number: 7, name: "งบ.pdf".to_string(), printer: "Office".to_string(), is_printing: true
            };
        assert_eq!(jobs, [job]);
        let words = answer(&[&[
            (tag::NAME, "printer-name", b"Office"),
            (tag::ENUM, "printer-state", &5_i32.to_be_bytes()),
            (tag::KEYWORD, "printer-state-reasons", b"toner-low-warning"),
            (tag::KEYWORD, "", b"media-empty-error"),
            (tag::INTEGER, "marker-levels", &(-1_i32).to_be_bytes()),
            (tag::INTEGER, "", &40_i32.to_be_bytes()),
            (tag::INTEGER, "", &12_i32.to_be_bytes()),
        ]]);
        let printers: Vec<Printer> = read_answer(&words).unwrap().1.iter().filter_map(printer_of).collect();
        assert_eq!(
            printers,
            [Printer { name: "Office".to_string(), need: Some(Need::Paper), ink: Some(12) }]
        );
        let prints = Prints { jobs, printers };
        assert_eq!(prints.need(), Some(Need::Paper));
        // An answer that ends in the middle, wherever that is.
        for end in 0..words.len() {
            assert!(read_answer(&words[..end]).is_none(), "{end}");
        }
        assert!(read_answer(&[2, 0, 0, 0, 0, 0, 0, 1, 0x44, 0, 0, 0, 0, 3]).is_none());
    }

    #[test]
    fn a_printer_says_what_it_needs() {
        let needs = |reason: &str| need_of(reason);
        assert_eq!(needs("media-jam"), Some(Need::Jam));
        assert_eq!(needs("marker-supply-low-report"), Some(Need::InkSoon));
        assert_eq!(needs("offline-report"), Some(Need::Away));
        assert_eq!(needs("fuser-over-temp-error"), Some(Need::Help));
        for nothing in
            ["none", "cups-waiting-for-job-completed", "", "-error-report", "spool-area-full-report"]
        {
            assert_eq!(needs(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn answers_of_the_web_server_are_read() {
        let read = |text: &str| read_http(&mut text.as_bytes());
        let plain = "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabcdef";
        assert_eq!(read(plain).unwrap(), (200, b"abc".to_vec()));
        let parts = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
                     3\r\nabc\r\n2;x=y\r\nde\r\n0\r\n\r\n";
        assert_eq!(read(parts).unwrap(), (200, b"abcde".to_vec()));
        assert_eq!(read("HTTP/1.1 401 Unauthorized\r\n\r\n").unwrap(), (401, Vec::new()));
        for odd in [
            "",
            "nonsense\r\n\r\n",
            "HTTP/1.1 x\r\n\r\n",
            "HTTP/1.1 200\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n",
        ] {
            assert!(read(odd).is_err(), "{odd:?}");
        }
        let endless = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\nabc";
        assert!(read(endless).is_err());
    }
}
