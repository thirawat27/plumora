//! What programs have to know when Plumora was put into a folder that the system does not look into.

use std::ffi::OsString;
use std::path::Path;

const DATA: &str = "XDG_DATA_DIRS";
const USUAL: &str = "/usr/local/share:/usr/share";

/// For all programs: where our icons and our own entries lie.
pub fn data() -> Option<(&'static str, String)> {
    let known = std::env::var(DATA).ok().filter(|known| !known.is_empty());
    with(&plumora_base::prefix().join("share"), known.as_deref().unwrap_or(USUAL)).map(|all| (DATA, all))
}

/// `None` if it is known already.
fn with(own: &Path, known: &str) -> Option<String> {
    let is_known = known.split(':').any(|folder| Path::new(folder) == own);
    // A colon would make two folders of it.
    let own = own.to_str().filter(|own| !is_known && !own.contains(':'))?;
    Some(format!("{known}:{own}"))
}

/// For the window manager, if its library for mice and keyboards came with it: how some of these have to be treated.
pub fn devices() -> Option<(&'static str, OsString)> {
    let folder = plumora_base::prefix().join("lib/plumora/libinput");
    folder.is_dir().then(|| ("LIBINPUT_QUIRKS_DIR", folder.into()))
}

#[cfg(test)]
mod tests {
    use super::{Path, USUAL, with};

    #[test]
    fn only_a_folder_that_is_not_known_is_added() {
        assert_eq!(with(Path::new("/usr/share"), USUAL), None);
        assert_eq!(with(Path::new("/usr/share"), "/a:/usr/share/"), None);
        assert_eq!(with(Path::new("/opt/p/share"), USUAL).as_deref(), Some("/usr/local/share:/usr/share:/opt/p/share"));
        assert_eq!(with(Path::new("/opt/a:b/share"), USUAL), None);
    }
}
