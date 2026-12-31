//! Makes the package of a distribution, in a container of it.

use std::fs;
use std::path::{Path, PathBuf};

use crate::containers::{folder_of_programs, image, inside, made};
use crate::distributions::{ALPINE, ANY, Distribution};
use crate::steps::{empty, output, run};

/// What `make` leaves behind.
pub struct Package {
    /// The folder with everything for this distribution.
    pub folder: PathBuf,
    pub file: PathBuf,
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The programs have to be there already.
pub fn make(root: &Path, distribution: Distribution) -> Result<Package, String> {
    println!("{}: making the package", distribution.name);
    let image = image(root, distribution, "build")?;
    let folder = made(root).join(distribution.name);
    empty(&folder)?;
    run(inside(root)
        .args(["--volume", &format!("{}:/programs:ro", folder_of_programs(root, distribution).display())])
        .args(["--volume", &format!("{}:/out", folder.display())])
        .args([&image, "sh", "/work/package/make.sh", version(), "/programs", "/out"]))?;
    let file = only_file(&folder)?;
    println!("{}: {}", distribution.name, file.display());
    // Only a machine without a network has to know what else is needed.
    if distribution == ANY || distribution == ALPINE {
        return Ok(Package { folder, file });
    }
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let needs = output(inside(root).args(["--volume", &format!("{}:/out:ro", folder.display())]).args([
        &image,
        "sh",
        "/work/package/depends.sh",
        "list",
        &format!("/out/{name}"),
    ]))?;
    let given = folder.join("given");
    empty(&given)?;
    fs::write(given.join("depends"), needs + "\n").map_err(|error| format!("{}: {error}", given.display()))?;
    Ok(Package { folder, file })
}

fn only_file(folder: &Path) -> Result<PathBuf, String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.is_file()).collect();
    match files.as_slice() {
        [file] => Ok(file.clone()),
        files => Err(format!("{} packages were made instead of one", files.len())),
    }
}
