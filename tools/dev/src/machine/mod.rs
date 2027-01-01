//! Uses a package in a virtual machine with its distribution: tools/machine/inside.sh says what is done there.

#[cfg(unix)]
mod asked;
#[cfg(unix)]
mod qemu;

use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(not(unix))]
use crate::containers::made;
use crate::containers::{dockerfile, inside};
use crate::distributions::{ALPINE, ANY, Distribution, others};
use crate::package::{PROGRAMS, Package, version};
use crate::steps::{quietly, run};

pub fn tries(root: &Path, distribution: Distribution, package: &Package) -> Result<(), String> {
    if distribution == ANY {
        return anywhere(root, package, &others());
    }
    if distribution == ALPINE {
        return anywhere(root, package, &[ALPINE.image]);
    }
    println!("{}: making the machine", distribution.name);
    let folder = package.folder.join("machine");
    quietly(
        dockerfile(root, distribution, "disk")
            .args(["--build-context", &format!("given={}", package.folder.join("given").display())])
            .args(["--output", &format!("type=local,dest={}", folder.display())])
            .arg(root),
    )?;
    let said = |error| format!("{}: {error}", folder.display());
    let name = package.file.file_name().unwrap_or_default();
    fs::copy(&package.file, folder.join(name)).map_err(said)?;
    fs::copy(package.folder.join(PROGRAMS), folder.join(PROGRAMS)).map_err(said)?;
    fs::copy(root.join("tools/machine/inside.sh"), folder.join("inside.sh")).map_err(said)?;
    // The login screen has a package of its own.
    let greeter = folder.join("greeter");
    let _ = fs::remove_dir_all(&greeter);
    fs::create_dir(&greeter).map_err(said)?;
    for file in fs::read_dir(package.folder.join("greeter")).map_err(said)? {
        let file = file.map_err(said)?;
        fs::copy(file.path(), greeter.join(file.file_name())).map_err(said)?;
    }
    fs::write(folder.join("version"), format!("{}\n", version())).map_err(said)?;
    run(Command::new("tar")
        .current_dir(&folder)
        .args(["-cf", "given.tar", "inside.sh", "version", "greeter", PROGRAMS])
        .arg(name))?;
    println!("{}: starting the machine", distribution.name);
    start_on_linux(root, &folder)
}

/// For distributions of which nobody makes a machine here. Containers have to be enough:
/// tools/machine/anywhere.sh starts the desktop there without a screen.
fn anywhere(root: &Path, package: &Package, images: &[&str]) -> Result<(), String> {
    let name = package.file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut failed = Vec::new();
    for image in images {
        let tried = run(inside(root)
            .args(["--volume", &format!("{}:/given:ro", package.folder.display()), image])
            .args(["sh", "/work/tools/machine/anywhere.sh", &format!("/given/{name}"), version()]));
        if tried.is_err() {
            failed.push(*image);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(format!("it does not work on {}", failed.join(", "))) }
}

#[cfg(unix)]
fn start_on_linux(_root: &Path, folder: &Path) -> Result<(), String> {
    start(folder)
}

/// Windows has no KVM of its own, but WSL does: this tool runs there again, built without a Linux toolchain.
#[cfg(not(unix))]
fn start_on_linux(root: &Path, folder: &Path) -> Result<(), String> {
    const LINUX: &str = "x86_64-unknown-linux-musl";
    let target = made(root).join("linux");
    run(Command::new("cargo")
        .current_dir(root)
        .args(["build", "--quiet", "--package", "plumora-dev", "--target", LINUX, "--target-dir"])
        .arg(&target))?;
    let program = target.join(LINUX).join("debug/plumora-dev");
    run(Command::new("wsl").args(["--exec", &in_wsl(&program), "start-machine", &in_wsl(folder)]))
}

/// `D:\a\b` is `/mnt/d/a/b` in WSL.
#[cfg(any(not(unix), test))]
fn in_wsl(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    match path.split_once(':') {
        Some((drive, rest)) => format!("/mnt/{}{rest}", drive.to_lowercase()),
        None => path,
    }
}

#[cfg(unix)]
pub fn start(folder: &Path) -> Result<(), String> {
    qemu::start(folder)
}

#[cfg(not(unix))]
pub fn start(_folder: &Path) -> Result<(), String> {
    Err("this runs on Linux only".to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_path_of_windows_has_a_name_in_wsl() {
        let name = super::in_wsl(std::path::Path::new(r"D:\os\plumora/target"));
        assert_eq!(name, "/mnt/d/os/plumora/target");
    }
}
