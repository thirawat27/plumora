//! Where Plumora was put, and where its programs lie that nobody starts by hand.

use std::path::{Path, PathBuf};

const USUAL: &str = "/usr";
const PROGRAMS: &str = "lib/plumora";

/// `PLUMORA_PROGRAMS` names another folder, to try out what has just been built.
pub fn place_of(program: &str) -> PathBuf {
    let named = std::env::var_os("PLUMORA_PROGRAMS").map(PathBuf::from);
    named.unwrap_or_else(|| prefix().join(PROGRAMS)).join(program)
}

/// The folder like `/usr` in which this program lies with the rest of Plumora.
pub fn prefix() -> PathBuf {
    around(std::env::current_exe().ok().as_deref())
}

/// Not every distribution has its programs in `/usr`, so this looks from where the program itself lies: in `bin`, or
/// beside the others.
fn around(own: Option<&Path>) -> PathBuf {
    let mut above = own.into_iter().flat_map(|own| own.ancestors().skip(2).take(2));
    above.find(|folder| folder.join(PROGRAMS).is_dir()).unwrap_or(Path::new(USUAL)).to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::{Path, USUAL, around};

    #[test]
    fn programs_are_found_wherever_the_desktop_was_put() {
        let folder = std::env::temp_dir().join(format!("plumora-place-{}", std::process::id()));
        let own = ["bin/plumora", "lib/plumora/plumora-bar"].map(|own| folder.join(own));
        assert!(own.iter().all(|own| around(Some(own)) == Path::new(USUAL)));
        std::fs::create_dir_all(folder.join("lib/plumora")).unwrap();
        assert!(own.iter().all(|own| around(Some(own)) == folder));
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(around(None), Path::new(USUAL));
    }
}
