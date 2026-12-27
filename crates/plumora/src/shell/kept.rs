//! The choices of the person, each in a small file.

use super::*;

#[cfg(test)]
thread_local! {
    /// The folder of a test that keeps something.
    pub static OF_TEST: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Where the choices of the person are.
fn choices_folder() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(folder) = OF_TEST.with_borrow(Option::clone) {
        return Some(folder);
    }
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

/// The same for what nobody else may read.
pub fn keep_secret(name: &str, text: &str) {
    use std::os::unix::fs::OpenOptionsExt;
    let Some(folder) = choices_folder() else { return };
    // What is written then has the rights of the file that is there.
    let made = std::fs::create_dir_all(&folder).and_then(|()| {
        std::fs::OpenOptions::new().append(true).create(true).mode(0o600).open(folder.join(name))
    });
    match made {
        Ok(_) => keep(name, text),
        Err(error) => eprintln!("the {name} was not kept: {error}"),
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
