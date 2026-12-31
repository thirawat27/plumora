//! Where the programs of Plumora lie that nobody starts by hand.

use std::path::{Path, PathBuf};

const USUAL: &str = "/usr/lib/plumora";

/// `PLUMORA_PROGRAMS` names another folder, to try out what has just been built.
pub fn place_of(program: &str) -> PathBuf {
    let named = std::env::var_os("PLUMORA_PROGRAMS").map(PathBuf::from);
    named.unwrap_or_else(|| beside(std::env::current_exe().ok().as_deref())).join(program)
}

/// Not every distribution has its programs in `/usr`, so they are looked for from where this one lies.
fn beside(own: Option<&Path>) -> PathBuf {
    let place = own.and_then(Path::parent).and_then(Path::parent).map(|prefix| prefix.join("lib/plumora"));
    place.filter(|place| place.is_dir()).unwrap_or_else(|| PathBuf::from(USUAL))
}

#[cfg(test)]
mod tests {
    use super::{Path, USUAL, beside};

    #[test]
    fn programs_are_found_wherever_the_desktop_was_put() {
        let folder = std::env::temp_dir().join(format!("plumora-place-{}", std::process::id()));
        let own = folder.join("bin/plumora-session");
        assert_eq!(beside(Some(&own)), Path::new(USUAL));
        std::fs::create_dir_all(folder.join("lib/plumora")).unwrap();
        assert_eq!(beside(Some(&own)), folder.join("lib/plumora"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(beside(None), Path::new(USUAL));
    }
}
