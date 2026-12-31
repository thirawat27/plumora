//! Where the daemon and the session are.

use std::env::var_os;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The socket of the daemon that belongs to this session. Somebody who is logged in twice has two of them.
pub fn socket() -> Result<PathBuf, String> {
    let display = var_os("WAYLAND_DISPLAY").map(PathBuf::from);
    // It can also be a whole path.
    of(display.as_deref().and_then(Path::file_name).unwrap_or("wayland-0".as_ref()))
}

/// The socket of the session itself, by the name that the window manager has for itself.
pub fn session_socket(display: &OsStr) -> Result<PathBuf, String> {
    let mut place = of(display)?.into_os_string();
    place.push(".session");
    Ok(place.into())
}

/// The one of this session.
pub fn own_session() -> Result<PathBuf, String> {
    session_socket(socket()?.file_name().unwrap_or_default())
}

fn of(display: &OsStr) -> Result<PathBuf, String> {
    let folder = var_os("XDG_RUNTIME_DIR").filter(|it| !it.is_empty()).ok_or("XDG_RUNTIME_DIR is not set")?;
    Ok(PathBuf::from(folder).join("plumora").join(display))
}
