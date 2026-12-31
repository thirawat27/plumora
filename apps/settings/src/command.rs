//! Programs of the system that change it. What needs more rights goes through `pkexec`, so that `plumora-ask` shows the
//! command.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use plumora_base::clean;

use crate::service::Why;

/// Those for the administrator are not everywhere where programs are looked for.
fn places() -> String {
    format!("{}:/usr/sbin:/sbin", std::env::var("PATH").unwrap_or_default())
}

pub fn is_there(program: &str) -> bool {
    places().split(':').any(|folder| !folder.is_empty() && Path::new(folder).join(program).is_file())
}

/// Somebody may be allowed to do it without a question.
pub fn with_rights(program: &str, words: &[&str]) -> Result<(), Why> {
    match run(program, words) {
        Err(Why::Missing) => Err(Why::Missing),
        Err(_) => {
            // `pkexec` wants to know where the program is, and looks only in the usual places.
            let all: Vec<&str> = [program].into_iter().chain(words.iter().copied()).collect();
            run("pkexec", &all).map(drop)
        }
        Ok(_) => Ok(()),
    }
}

/// In English, as the answer is read here. Nobody can be asked for a password on the way.
pub fn run(program: &str, words: &[&str]) -> Result<String, Why> {
    let ran = Command::new(program).args(words).env("LC_ALL", "C").env("PATH", places()).stdin(Stdio::null()).output();
    let ran = ran.map_err(|error| match error.kind() {
        ErrorKind::NotFound => Why::Missing,
        _ => Why::Other(error.to_string()),
    })?;
    if ran.status.success() {
        return Ok(String::from_utf8_lossy(&ran.stdout).into_owned());
    }
    let text = clean(String::from_utf8_lossy(&ran.stderr).trim());
    Err(match ran.status.code() {
        // Somebody has said no, or may not.
        Some(126 | 127) if program == "pkexec" => Why::NotAllowed,
        _ if text.contains("not running") || text.contains("Bad file descriptor") || text.contains("refused") => {
            Why::Missing
        }
        _ => Why::Other(text),
    })
}
