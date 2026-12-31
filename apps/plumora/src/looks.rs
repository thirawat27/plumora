//! How the desktop looks, as a file.

use std::fs;
use std::path::Path;

use plumora_programs::{home, own_folder};
use plumora_settings::{Settings, pack, unpack};

use crate::failure::Failure;

pub fn save(file: &str) -> Result<(), Failure> {
    let place = Settings::place().map_err(Failure::Failed)?;
    let look = pack(&Settings::load(&place)?, &home())?;
    plumora_base::write_whole(Path::new(file), look.as_bytes()).map_err(|error| failed(file, &error.to_string()))
}

/// The desktop sees the new file with the settings by itself.
pub fn open(file: &str) -> Result<(), Failure> {
    let text = fs::read_to_string(file).map_err(|error| failed(file, &error.to_string()))?;
    let place = Settings::place().map_err(Failure::Failed)?;
    let mut settings = Settings::load(&place)?;
    let data = own_folder(&|name| std::env::var_os(name), "XDG_DATA_HOME", ".local/share");
    let pictures = data.ok_or_else(|| Failure::Failed("HOME is not set".into()))?.join("plumora/pictures");
    unpack(&text, &mut settings, &pictures).map_err(|why| failed(file, &why))?;
    Ok(settings.save(&place)?)
}

fn failed(file: &str, why: &str) -> Failure {
    Failure::Failed(format!("{file}: {why}"))
}
