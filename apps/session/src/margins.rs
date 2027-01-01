//! Room around what terminals write. Windows have round corners, and some terminals begin right at the edge, where the
//! corners would cut the letters. Whoever has settings of their own for the terminal keeps them.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use plumora_base::complain;

const FOLDERS: &str = "XDG_CONFIG_DIRS";
const USUAL: &str = "/etc/xdg";
const TERMINAL: &str = "foot/foot.ini";

/// For all programs: where the usual settings of the computer lie, and ours before them.
pub fn config() -> Option<(&'static str, String)> {
    let known = std::env::var(FOLDERS).ok().filter(|known| !known.is_empty()).unwrap_or_else(|| USUAL.into());
    let own = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("plumora/usual");
    match with(&own, &known) {
        Ok(all) => all.map(|all| (FOLDERS, all)),
        Err(error) => {
            complain!("plumora-session: terminals have no room around their letters: {error}");
            None
        }
    }
}

/// `None` if the name of the folder cannot stand in such a list.
fn with(own: &Path, known: &str) -> io::Result<Option<String>> {
    let Some(name) = own.to_str().filter(|own| !own.contains([':', '\n'])) else { return Ok(None) };
    let file = own.join(TERMINAL);
    fs::create_dir_all(file.parent().unwrap_or(own))?;
    fs::write(&file, settings(known))?;
    if known.split(':').any(|folder| OsStr::new(folder) == own) {
        return Ok(Some(known.into()));
    }
    Ok(Some(format!("{name}:{known}")))
}

/// The terminal reads only the first file that it finds, so what the computer has for it comes after ours and counts
/// more.
fn settings(known: &str) -> String {
    let next = known.split(':').map(|folder| Path::new(folder).join(TERMINAL));
    let next =
        next.filter(|file| !file.ends_with(Path::new("plumora/usual").join(TERMINAL))).find(|file| file.is_file());
    let next = next.as_deref().and_then(Path::to_str).map(|file| format!("include={file}\n"));
    format!("pad=10x8 center\n{}", next.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::with;

    #[test]
    fn what_the_computer_says_counts_more() {
        let all = std::env::temp_dir().join(format!("plumora-margins-{}", std::process::id()));
        let (own, system) = (all.join("plumora/usual"), all.join("system"));
        let known = format!("/nowhere:{}", system.display());
        let read = || fs::read_to_string(own.join("foot/foot.ini")).unwrap();
        let both = with(&own, &known).unwrap().unwrap();
        assert_eq!(both, format!("{}:{known}", own.display()));
        assert_eq!(read(), "pad=10x8 center\n");
        fs::create_dir_all(system.join("foot")).unwrap();
        fs::write(system.join("foot/foot.ini"), "font=Mono\n").unwrap();
        // The session may have been started from another one.
        assert_eq!(with(&own, &both).unwrap().unwrap(), both);
        assert_eq!(read(), format!("pad=10x8 center\ninclude={}/foot/foot.ini\n", system.display()));
        assert_eq!(with(&all.join("a:b"), &known).unwrap(), None);
        fs::remove_dir_all(all).unwrap();
    }
}
