//! `undora-desktop page`: takes a page from the input to the desktop that runs, and prints the answer. See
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
    let mut name = String::new();
    if let Some(file) = file {
        let mut page = Vec::new();
        std::io::stdin().read_to_end(&mut page)?;
        if page.is_empty() {
            return Err("the input is empty: it has to be a page".into());
        }
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(file)?.write_all(&page)?;
        name = file.to_string_lossy().into_owned();
    }
    socket.set_read_timeout(Some(PATIENCE))?;
    send(&["page".to_string(), name, place.to_string_lossy().into_owned()])?;
    let mut text = vec![0; 1 << 18];
    let length = socket.recv(&mut text).map_err(|error| format!("no answer: {error}"))?;
    if &text[..length] != HERE.as_bytes() {
        return Err("the desktop does not know pages".into());
    }
    if file.is_none() {
        return Ok(String::new());
    }
    loop {
        match socket.recv(&mut text) {
            Ok(length) => return Ok(String::from_utf8_lossy(&text[..length]).into_owned()),
            // Without the desktop nobody answers any more.
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if !is_there(desktop) {
                    return Ok(String::new());
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error.into()),
        }
    }
}

/// Whether somebody still listens at a socket.
pub fn is_there(place: &Path) -> bool {
    UnixDatagram::unbound().and_then(|socket| socket.connect(place)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_socket_without_its_program_is_empty() {
        let place = std::env::temp_dir().join(format!("undora-there-{}", std::process::id()));
        assert!(!is_there(&place));
        let socket = UnixDatagram::bind(&place).unwrap();
        assert!(is_there(&place));
        drop(socket);
        assert!(place.exists() && !is_there(&place));
        std::fs::remove_file(place).unwrap();
    }
}
