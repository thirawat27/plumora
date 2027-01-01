//! `plumora-send`: a small window that gives files to a phone in the same network, or takes some from it.

mod address;
mod names;
mod page;
mod request;
mod server;
mod take;
mod wanted;
mod window;

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use plumora_base::complain;
use plumora_look::programs::{named_folder, own_folder, text_of};

use window::Sending;

/// Nobody has a larger `user-dirs.dirs`.
const MOST: u64 = 1 << 16;

fn main() -> ExitCode {
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    let shown = wanted::read(&words, downloads()).and_then(|job| {
        let mut sending = Sending::new(job).map_err(|error| error.to_string())?;
        plumora_look::run(&mut sending)
    });
    match shown {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            complain!("plumora: {why}");
            ExitCode::FAILURE
        }
    }
}

fn downloads() -> Option<PathBuf> {
    let variable = |name: &str| std::env::var_os(name);
    let home = variable("HOME").map(PathBuf::from).filter(|home| home.is_absolute())?;
    let named = own_folder(&variable, "XDG_CONFIG_HOME", ".config")?.join("user-dirs.dirs");
    let named = named_folder(&text_of(&named, MOST).unwrap_or_default(), "DOWNLOAD", &home);
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}
