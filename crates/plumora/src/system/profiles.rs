//! The color profiles of the screens. The compositor reads the one that has the name of a screen from a folder of
//! the desktop, so that it stays when the file from which it came is gone.

use super::*;
use std::io::Read;

/// Which one each screen has: its name and the file, one line each.
const CHOICE: &str = "color-profiles";
const DEEPEST: usize = 4;
const MOST: usize = 400;
const LARGEST: u64 = 32 << 20;

/// The files on this computer that can be chosen.
pub fn profiles() -> Vec<PathBuf> {
    let mut all = Vec::new();
    let own = crate::folders::data();
    let own = own.iter().flat_map(|data| [data.join("icc"), data.join("color/icc")]);
    let shared =
        ["/usr/local/share/color/icc", "/usr/share/color/icc", "/var/lib/color/icc"].map(PathBuf::from);
    for folder in own.chain(shared) {
        look_into(&folder, DEEPEST, &mut all);
    }
    all.sort_by_key(|file| name_of(file).to_lowercase());
    all
}

fn look_into(folder: &Path, deep: usize, all: &mut Vec<PathBuf>) {
    for entry in folder.read_dir().into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if deep > 0 {
                look_into(&path, deep - 1, all);
            }
        } else if all.len() < MOST && is_for_a_screen(&path) {
            all.push(path);
        }
    }
}

/// Those of printers and cameras are in the same folders.
fn is_for_a_screen(file: &Path) -> bool {
    let kind = file.extension().unwrap_or_default().to_ascii_lowercase();
    let mut head = [0; 40];
    (kind == "icc" || kind == "icm")
        && file.metadata().is_ok_and(|facts| facts.is_file() && facts.len() <= LARGEST)
        && std::fs::File::open(file).and_then(|mut file| file.read_exact(&mut head)).is_ok()
        && (&head[12..20], &head[36..40]) == (b"mntrRGB ", b"acsp")
}

pub fn name_of(file: &Path) -> String {
    file.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Where the compositor looks for the one of this screen.
fn place_of(screen: &str) -> Option<PathBuf> {
    if screen.is_empty() || screen.starts_with('.') || screen.contains(['/', '\t', '\n']) {
        return None;
    }
    Some(crate::folders::config()?.join("plumora/profiles").join(format!("{screen}.icc")))
}

/// The screens that have one, and which.
pub fn chosen_profiles() -> Vec<(String, PathBuf)> {
    let all = read_choice(&kept(CHOICE).unwrap_or_default());
    all.into_iter().filter(|(screen, _)| place_of(screen).is_some_and(|place| place.exists())).collect()
}

fn read_choice(text: &str) -> Vec<(String, PathBuf)> {
    let lines = text.lines().filter_map(|line| line.split_once('\t'));
    lines.map(|(screen, file)| (screen.to_string(), PathBuf::from(file))).collect()
}

/// Gives a screen a profile or takes it away, and says which ones there are then.
pub fn choose_profile(screen: &str, file: Option<&Path>) -> std::io::Result<Vec<(String, PathBuf)>> {
    let place = place_of(screen).ok_or(std::io::ErrorKind::InvalidInput)?;
    match file {
        Some(file) => {
            std::fs::create_dir_all(place.parent().unwrap_or(&place))?;
            // The compositor never sees half of one.
            let new = place.with_extension("new");
            std::fs::copy(file, &new)?;
            std::fs::rename(&new, &place)?;
        }
        None => match std::fs::remove_file(&place) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        },
    }
    let mut all = read_choice(&kept(CHOICE).unwrap_or_default());
    all.retain(|(known, _)| known != screen);
    all.extend(file.map(|file| (screen.to_string(), file.to_path_buf())));
    let lines = all.iter().map(|(screen, file)| format!("{screen}\t{}\n", file.display()));
    keep(CHOICE, &lines.collect::<String>());
    run(&["labwc", "--reconfigure"]);
    Ok(chosen_profiles())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_profiles_of_screens_are_offered() {
        let folder = std::env::temp_dir().join(format!("plumora-profiles-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("vendor")).unwrap();
        let mut head = [0; 128];
        head[12..20].copy_from_slice(b"mntrRGB ");
        head[36..40].copy_from_slice(b"acsp");
        std::fs::write(folder.join("vendor/My Screen.ICM"), head).unwrap();
        std::fs::write(folder.join("other.txt"), head).unwrap();
        std::fs::write(folder.join("short.icc"), b"mntr").unwrap();
        head[12..16].copy_from_slice(b"prtr");
        std::fs::write(folder.join("printer.icc"), head).unwrap();
        let mut all = Vec::new();
        look_into(&folder, DEEPEST, &mut all);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(all.iter().map(|file| name_of(file)).collect::<Vec<_>>(), ["My Screen"]);
    }

    #[test]
    fn a_screen_is_the_name_of_a_file() {
        assert!(place_of("DP-1").unwrap().ends_with("plumora/profiles/DP-1.icc"));
        assert!(["", "..", "a/b", "a\tb"].iter().all(|name| place_of(name).is_none()));
        let all = read_choice("DP-1\t/a b/c.icc\nbroken\n");
        assert_eq!(all, [("DP-1".to_string(), PathBuf::from("/a b/c.icc"))]);
    }
}
