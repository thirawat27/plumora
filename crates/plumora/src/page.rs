//! `plumora page`: takes a page from the input to the desktop that runs, and prints the answer. See
//! `undora_shared::page`.

use crate::{ANSWER, send, socket};
use std::error::Error;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::Path;
use std::time::Duration;

/// How the files are called through which the pages go.
pub const PAGE: &str = "undora-page-";
/// What the desktop says at once. A question without a page only wants to hear this.
pub const HERE: &str = "here";
/// How long the desktop may take for that. One from before an update does not know the word and says nothing.
const PATIENCE: Duration = Duration::from_millis(1500);
/// So many times it looks for a desktop that starts again.
const LOOKS: u32 = 8;
/// More than this is no page.
const LARGEST: u64 = 4 * 1024 * 1024;

pub fn ask(only_look: bool) -> Result<(), Box<dyn Error>> {
    let desktop = socket().ok_or("there is no session")?;
    let own = |name: &str| desktop.with_file_name(format!("{name}{}", std::process::id()));
    let (place, file) = (own(ANSWER), own(PAGE));
    // One that a program with the same number has left.
    _ = std::fs::remove_file(&place);
    _ = std::fs::remove_file(&file);
    let socket = UnixDatagram::bind(&place)?;
    let answer = talk(&socket, &desktop, &place, (!only_look).then_some(&file));
    _ = std::fs::remove_file(&place);
    _ = std::fs::remove_file(&file);
    print!("{}", answer?);
    Ok(())
}

/// The answer is empty when the page was closed.
fn talk(
    socket: &UnixDatagram,
    desktop: &Path,
    place: &Path,
    file: Option<&Path>,
) -> Result<String, Box<dyn Error>> {
    let mut page = Vec::new();
    if file.is_some() {
        std::io::stdin().read_to_end(&mut page)?;
        if page.is_empty() {
            return Err("the input is empty: it has to be a page".into());
        }
    }
    socket.set_read_timeout(Some(PATIENCE))?;
    let mut one = hand_over(socket, desktop, place, file, &page)?;
    if file.is_none() {
        return Ok(String::new());
    }
    let asker = std::os::unix::process::parent_id();
    let mut is_second = false;
    let mut text = vec![0; 1 << 18];
    loop {
        match socket.recv(&mut text) {
            Ok(length) => return Ok(String::from_utf8_lossy(&text[..length]).into_owned()),
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                // Whoever asked has gone, so nobody reads the answer.
                if std::os::unix::process::parent_id() != asker {
                    return Ok(String::new());
                }
                if listens(&one) {
                    continue;
                }
                // The desktop has gone. One that starts again gets the page once more, but not for ever: it may
                // be the page that ends it.
                let is_back = !is_second
                    && (0..LOOKS).any(|look| {
                        std::thread::sleep(PATIENCE * look.min(1));
                        is_there(desktop)
                    });
                if !is_back {
                    return Ok(String::new());
                }
                is_second = true;
                one = hand_over(socket, desktop, place, file, &page)?;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// Gives the page to the desktop, and says to which one: another that starts later has the same name.
fn hand_over(
    socket: &UnixDatagram,
    desktop: &Path,
    place: &Path,
    file: Option<&Path>,
    page: &[u8],
) -> Result<UnixDatagram, Box<dyn Error>> {
    let one = UnixDatagram::unbound()?;
    one.connect(desktop).map_err(|error| format!("no desktop answers: {error}"))?;
    one.set_nonblocking(true)?;
    let mut name = String::new();
    if let Some(file) = file {
        _ = std::fs::remove_file(file);
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?.write_all(page)?;
        name = file.to_string_lossy().into_owned();
    }
    send(&["page".to_string(), name, place.to_string_lossy().into_owned()])?;
    let mut text = [0; 16];
    let length = socket.recv(&mut text).map_err(|error| format!("no answer: {error}"))?;
    if &text[..length] != HERE.as_bytes() {
        return Err("the desktop does not know pages".into());
    }
    Ok(one)
}

/// Whether the one that this is connected to still listens. It hears an empty word, which means nothing.
fn listens(one: &UnixDatagram) -> bool {
    one.send(&[]).map_or_else(|error| error.kind() == ErrorKind::WouldBlock, |_| true)
}

/// Says something to a program that waits. It can be slow or deaf, but the desktop never waits.
pub fn tell(place: &Path, text: &str) -> std::io::Result<()> {
    let socket = UnixDatagram::unbound()?;
    socket.set_nonblocking(true)?;
    socket.send_to(text.as_bytes(), place).map(|_| ())
}

/// The text of a page. The name can also lead to a pipe or a device, which would hold up the desktop for ever.
pub fn read(file: &Path) -> std::io::Result<String> {
    let nonblock = rustix::fs::OFlags::NONBLOCK.bits() as i32;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(nonblock).open(file)?;
    let about = file.metadata()?;
    if !about.is_file() || about.len() > LARGEST {
        return Err(std::io::Error::other("this is no page"));
    }
    let mut text = String::new();
    file.take(LARGEST).read_to_string(&mut text)?;
    Ok(text)
}

/// Whether somebody still listens at a socket.
pub fn is_there(place: &Path) -> bool {
    UnixDatagram::unbound().and_then(|socket| socket.connect(place)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program that another test starts at this moment holds a closed socket until it really runs.
    fn becomes(is_so: impl Fn() -> bool) -> bool {
        (0..200).any(|_| is_so() || (std::thread::sleep(std::time::Duration::from_millis(10)), false).1)
    }

    /// Whether it ends at all: it runs beside, so that a wait is no test that never ends.
    fn ends(act: impl FnOnce() + Send + 'static) -> bool {
        let (done, is_done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            act();
            _ = done.send(());
        });
        is_done.recv_timeout(Duration::from_secs(5)).is_ok()
    }

    #[test]
    fn a_program_that_never_reads_holds_nobody_up() {
        let place = std::env::temp_dir().join(format!("undora-deaf-{}", std::process::id()));
        let _deaf = UnixDatagram::bind(&place).unwrap();
        let to = place.clone();
        assert!(ends(move || assert!((0..2000).any(|_| tell(&to, "word").is_err()))));
        std::fs::remove_file(place).unwrap();
    }

    #[test]
    fn only_a_file_is_a_page() {
        let folder = std::env::temp_dir().join(format!("undora-read-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (pipe, zero, long) = (folder.join("pipe"), folder.join("zero"), folder.join("long"));
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        std::os::unix::fs::symlink("/dev/zero", &zero).unwrap();
        std::fs::File::create(&long).unwrap().set_len(LARGEST + 1).unwrap();
        assert!(ends(move || assert!([pipe, zero, long].iter().all(|file| read(file).is_err()))));
        std::fs::write(folder.join("page"), "title\tone\n").unwrap();
        assert_eq!(read(&folder.join("page")).unwrap(), "title\tone\n");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_socket_without_its_program_is_empty() {
        let place = std::env::temp_dir().join(format!("undora-there-{}", std::process::id()));
        assert!(!is_there(&place));
        let socket = UnixDatagram::bind(&place).unwrap();
        assert!(is_there(&place));
        drop(socket);
        assert!(place.exists() && becomes(|| !is_there(&place)));
        std::fs::remove_file(place).unwrap();
    }

    #[test]
    fn another_program_at_the_same_place_is_not_the_same() {
        let place = std::env::temp_dir().join(format!("undora-same-{}", std::process::id()));
        let first = UnixDatagram::bind(&place).unwrap();
        let one = UnixDatagram::unbound().unwrap();
        one.connect(&place).unwrap();
        assert!(listens(&one));
        drop(first);
        std::fs::remove_file(&place).unwrap();
        let _second = UnixDatagram::bind(&place).unwrap();
        assert!(is_there(&place) && becomes(|| !listens(&one)));
        std::fs::remove_file(place).unwrap();
    }
}
