//! Tells the daemon which part of the desktop has ended by itself, so that it stands in the list of them.

use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use plumora_link::{Act, Crash, CrashAct, Ended, Talk, session_socket};

/// By then the daemon itself is there again, if it was that one. When the session ends, so does this.
const LATER: Duration = Duration::from_secs(4);

/// Where the daemon is. Without one nobody hears it, and the log of the session has it anyway.
static PLACE: OnceLock<PathBuf> = OnceLock::new();

/// `display` is the name of the window manager.
pub fn follow(display: &str) {
    // The socket of the session has the same name with an end of its own.
    if let Ok(place) = session_socket(display.as_ref()) {
        let _ = PLACE.set(place.with_extension(""));
    }
}

pub fn tell(name: &str, ended: &ExitStatus, long: Duration) {
    let how = match (ended.signal(), ended.code()) {
        (Some(signal), _) => Ended::Signal(signal),
        (None, code) => Ended::Code(code.unwrap_or_default()),
    };
    if !how.is_crash() {
        return;
    }
    let crash = Crash {
        number: 0,
        program: String::new(),
        name: name.into(),
        file: plumora_base::place_of(name).to_string_lossy().into_owned(),
        process: 0,
        how,
        time: 0,
        long: long.as_secs(),
        times: 1,
        is_part: true,
        record: None,
    };
    let Some(place) = PLACE.get() else { return };
    thread::spawn(move || {
        thread::sleep(LATER);
        let _ = Talk::begin(place).and_then(|mut talk| talk.act(Act::Crash(CrashAct::Tell(crash))));
    });
}
