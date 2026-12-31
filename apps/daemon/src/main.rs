//! `plumora-daemon`: keeps the settings, and tells the parts of the desktop how everything is. It shows nothing itself.

mod door;
mod hub;
mod keeper;

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use hub::Hub;
use keeper::Keeper;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("plumora-daemon: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let place = plumora_link::socket()?;
    let listener = door::open(&place).map_err(|error| format!("{}: {error}", place.display()))?;
    let hub = Arc::new(Hub::default());
    let keeper = Keeper::start(settings()?, Arc::clone(&hub));
    hub.serve(&listener, move |act| keeper.act(act)).map_err(|error| error.to_string())
}

/// The file with the settings.
fn settings() -> Result<PathBuf, String> {
    let named = |name| std::env::var_os(name).map(PathBuf::from).filter(|it: &PathBuf| it.is_absolute());
    let folder = named("XDG_CONFIG_HOME").or_else(|| Some(named("HOME")?.join(".config")));
    Ok(folder.ok_or("there is no HOME")?.join("plumora/settings.toml"))
}
