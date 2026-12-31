//! The containers of package/Dockerfile, in which everything is built. The project is only read there.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use crate::distributions::{ALL, Distribution};
use crate::steps::{empty, quietly, run};

/// The version of Rust in the containers.
const RUST: &str = "1.101.0";

/// Where everything goes that this tool makes.
pub fn made(root: &Path) -> PathBuf {
    root.join("target/plumora")
}

pub fn docker() -> Command {
    Command::new("docker")
}

/// The start of building a part of package/Dockerfile. The folder of the project has to follow at the end.
pub fn dockerfile(root: &Path, distribution: Distribution, target: &str) -> Command {
    let mut command = docker();
    command.args(["build", "--progress", "plain", "--target", target, "--file"]).arg(root.join("package/Dockerfile"));
    command.args(["--build-arg", &format!("IMAGE={}", distribution.image), "--build-arg", &format!("RUST={RUST}")]);
    command
}

/// Makes the container `build` or `rust` and says its name.
pub fn image(root: &Path, distribution: Distribution, target: &str) -> Result<String, String> {
    let name = format!("plumora-{target}-{}", distribution.name);
    quietly(dockerfile(root, distribution, target).args(["--tag", &name]).arg(root))?;
    Ok(name)
}

/// The start of running something in a container with the project at /work.
pub fn inside(root: &Path) -> Command {
    let mut command = docker();
    // The screens of the tests lie in shared memory, and the 64 MB that Docker gives are too few for all at once.
    command.args(["run", "--rm", "--shm-size", "1g", "--volume", &format!("{}:/work:ro", root.display())]);
    command
}

/// The same with what Cargo keeps, so that it does not build everything each time.
fn cargo(root: &Path, distribution: Distribution) -> Command {
    let mut command = inside(root);
    command.args(["--volume", &format!("plumora-target-{}:/target", distribution.name)]).args([
        "--volume",
        "plumora-registry:/opt/cargo/registry",
        "--env",
        "CARGO_TARGET_DIR=/target",
    ]);
    command
}

/// Builds the programs in Rust for all distributions and says in which folder they are.
pub fn programs(root: &Path) -> Result<PathBuf, String> {
    let oldest = ALL[0];
    let image = image(root, oldest, "rust")?;
    let folder = made(root).join("programs");
    empty(&folder)?;
    let build = "cargo build --quiet --release --locked --workspace --exclude plumora-dev && \
                 find /target/release -maxdepth 1 -name 'plumora-*' -type f -executable -exec cp {} /out/ \\;";
    run(cargo(root, oldest).args(["--volume", &format!("{}:/out", folder.display()), &image, "sh", "-c", build]))?;
    Ok(folder)
}

/// Runs the tests in C and those in Rust at the same time.
pub fn test(root: &Path, distribution: Distribution) -> Result<(), String> {
    let image = image(root, distribution, "rust")?;
    let rust = "cargo clippy --quiet --locked --workspace --all-targets -- -D warnings && \
                cargo test --quiet --locked --workspace";
    let (c, rust) = thread::scope(|scope| {
        let c = scope.spawn(|| run(inside(root).args([&image, "sh", "/work/wm/tests/run.sh"])));
        let rust = run(cargo(root, distribution).args([&image, "sh", "-c", rust]));
        (c.join().expect("it only waits"), rust)
    });
    c.map_err(|error| format!("the window manager: {error}"))?;
    rust.map_err(|error| format!("the programs in Rust: {error}"))
}
