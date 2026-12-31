//! Where the daemon is.

use std::env::var_os;
use std::path::PathBuf;

/// The socket of the daemon that belongs to this session. Somebody who is logged in twice has two of them.
pub fn socket() -> Result<PathBuf, String> {
    let folder = var_os("XDG_RUNTIME_DIR").filter(|it| !it.is_empty()).ok_or("XDG_RUNTIME_DIR is not set")?;
    let display = var_os("WAYLAND_DISPLAY").map(PathBuf::from);
    // It can also be a whole path.
    let session = display.as_deref().and_then(|it| it.file_name()).unwrap_or("wayland-0".as_ref());
    Ok(PathBuf::from(folder).join("plumora").join(session))
}
