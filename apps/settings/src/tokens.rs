//! The security keys that may unlock the screens, and how another one is added with `pamu2fcfg`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use plumora_base::{User, clean, forget, has_token, is_token, keep_tokens, tokens};

use crate::service::Why;

const MAKER: &str = "pamu2fcfg";
const MODULE: &str = "pam_u2f.so";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub count: usize,
    /// One is plugged in.
    pub is_there: bool,
    /// What checks them and what adds them is installed.
    pub can: bool,
}

pub fn read() -> Result<Tokens, Why> {
    Ok(Tokens { count: tokens().len(), is_there: has_token(), can: has_module() && has_maker() })
}

fn has_maker() -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|it| it.join(MAKER).is_file()))
}

/// Each distribution has another folder for the modules of PAM.
fn has_module() -> bool {
    let folders = ["/usr/lib", "/usr/lib64", "/lib", "/lib64", "/usr/local/lib", "/run/current-system/sw/lib"];
    folders.iter().any(|folder| {
        let is_in = |folder: &Path| folder.join("security").join(MODULE).is_file();
        let folder = Path::new(folder);
        is_in(folder) || folder.read_dir().is_ok_and(|mut all| all.any(|it| it.is_ok_and(|it| is_in(&it.path()))))
    })
}

/// Waits until somebody has touched it. `pin` is empty if the key has none.
pub fn add(pin: String) -> Result<(), Why> {
    let login = User::of(User::own_number()).ok_or_else(|| Why::Other("this user is not known".into()))?.login;
    let new = ask(Command::new(MAKER).args(["--nouser", "--username", &login]), pin)?;
    let mut all = tokens();
    all.push(new);
    keep_tokens(&login, &all).map_err(|error| Why::Other(error.to_string()))
}

pub fn remove(place: usize) -> Result<(), Why> {
    let login = User::of(User::own_number()).ok_or_else(|| Why::Other("this user is not known".into()))?.login;
    let mut all = tokens();
    if place < all.len() {
        all.remove(place);
    }
    keep_tokens(&login, &all).map_err(|error| Why::Other(error.to_string()))
}

fn ask(command: &mut Command, pin: String) -> Result<String, Why> {
    let failed = |error: std::io::Error| Why::Other(error.to_string());
    let command = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut process = command.env("LC_ALL", "C").spawn().map_err(failed)?;
    if let Some(mut input) = process.stdin.take() {
        // It does not listen if the key has no PIN.
        let _ = input.write_all(pin.as_bytes()).and_then(|()| input.write_all(b"\n"));
    }
    forget(pin);
    let done = process.wait_with_output().map_err(failed)?;
    let text = String::from_utf8_lossy(&done.stdout);
    let new = text.trim().trim_start_matches(':');
    if done.status.success() && is_token(new) {
        return Ok(new.to_string());
    }
    let why = String::from_utf8_lossy(&done.stderr);
    // It says each time for which device it wants the PIN.
    let why = why.split(['\n', '\r']).rev().find(|line| !line.trim().is_empty()).unwrap_or_default();
    Err(Why::Other(clean(why.rsplit("PIN for").next().unwrap_or_default().trim())))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::ask;
    use crate::service::Why;

    #[test]
    fn a_key_is_added_when_it_says_what_it_is_known_by() {
        let run = |text: &str, pin: &str| ask(Command::new("sh").args(["-c", text]), pin.into());
        let pinned = r#"read -r pin; [ "$pin" = 1234 ] && printf ':aGk=,a2V5,es256,+presence'"#;
        assert_eq!(run(pinned, "1234").unwrap(), "aGk=,a2V5,es256,+presence");
        let wrong = "echo 'error: fido_dev_make_cred (49) FIDO_ERR_PIN_INVALID' >&2; exit 1";
        assert_eq!(run(wrong, "1"), Err(Why::Other("error: fido_dev_make_cred (49) FIDO_ERR_PIN_INVALID".into())));
        let counts = r"printf 'you have 1 seconds\rNo FIDO authenticator found. Aborting.  \n' >&2; exit 1";
        assert_eq!(run(counts, ""), Err(Why::Other("No FIDO authenticator found. Aborting.".into())));
        assert!(run("echo nonsense", "").is_err() && run("exit 0", "").is_err());
    }
}
