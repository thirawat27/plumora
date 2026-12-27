//! The choices of the person, each in a small file.

use super::*;

/// Where the choices of the person are.
fn choices_folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".config/plumora"))
}

pub fn kept(name: &str) -> Option<String> {
    std::fs::read_to_string(choices_folder()?.join(name)).ok()
}

/// Writes a file for other programs that is only ours, or takes it away without a text.
pub fn keep_in(file: &Path, text: Option<&str>) {
    let done = match text {
        Some(text) => std::fs::create_dir_all(file.parent().unwrap_or(file))
            .and_then(|()| undora_shared::files::write_whole(file, text.as_bytes())),
        None if file.symlink_metadata().is_ok() => std::fs::remove_file(file),
        None => Ok(()),
    };
    if let Err(error) = done {
        eprintln!("{} stays as it is: {error}", file.display());
    }
}

/// Keeps it in one step: whoever reads the file finds what was there or what is new, and never a half.
pub fn keep(name: &str, text: &str) {
    let Some(folder) = choices_folder() else { return };
    let written = std::fs::create_dir_all(&folder)
        .and_then(|()| undora_shared::files::write_whole(&folder.join(name), text.as_bytes()));
    if let Err(error) = written {
        eprintln!("the {name} was not kept: {error}");
    }
}
