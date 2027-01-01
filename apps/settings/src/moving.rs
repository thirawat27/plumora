//! All settings as one file, and one that somebody has opened.

use std::path::PathBuf;

use plumora_look::programs::{home, own_folder};
use plumora_look::settings::{Arrival, Settings, can_move_back, move_in, pack_all};

const USUAL: &str = "~/Plumora.move";

/// A file that somebody has opened, and what they want of it.
pub struct Arriving {
    pub arrival: Arrival,
    pub with_commands: bool,
    pub is_open: bool,
}

/// What somebody does with the file, and what came of it.
pub struct Moving {
    pub path: String,
    /// The words below the name.
    pub said: String,
    pub arriving: Option<Arriving>,
    pub can_go_back: bool,
}

impl Default for Moving {
    fn default() -> Self {
        Self { path: USUAL.into(), said: String::new(), arriving: None, can_go_back: can_move_back() }
    }
}

/// A place as somebody types it.
pub fn place_of(path: &str) -> PathBuf {
    path.strip_prefix("~/").map_or_else(|| PathBuf::from(path), |rest| home().join(rest))
}

/// Says what could not be packed.
pub fn save(path: &str) -> Result<Vec<String>, String> {
    let settings = Settings::load(&Settings::place()?).map_err(|error| error.to_string())?;
    let parcel = pack_all(&settings, &home());
    let written = plumora_base::write_whole(&place_of(path), parcel.text.as_bytes());
    written.map(|()| parcel.left).map_err(|error| error.to_string())
}

/// The daemon sees the new file with the settings by itself.
pub fn bring(arriving: &Arriving) -> Result<(), String> {
    let data = own_folder(&|name| std::env::var_os(name), "XDG_DATA_HOME", ".local/share").ok_or("HOME is not set")?;
    let pictures: PathBuf = data.join("plumora/pictures");
    move_in(&arriving.arrival, &pictures, arriving.with_commands)
}
