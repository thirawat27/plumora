//! The containers of package/Dockerfile, in which everything is built. The project is only read there.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::distributions::Distribution;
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
    command.args(["run", "--rm", "--volume", &format!("{}:/work:ro", root.display())]);
    command
}

/// Cargo takes what is newer than the code for a build of it, also when another copy of the project was built there.
/// Each call of `cargo clean` knows only one of the two profiles.
const FORGET_OTHERS: &str = "[ \"$(cat /target/project 2> /dev/null)\" = \"$PROJECT\" ] || { \
    cargo clean --quiet --workspace && cargo clean --quiet --workspace --release && \
    echo \"$PROJECT\" > /target/project; }";

/// The same with what Cargo keeps, so that it does not build everything each time. What `more` gives to Docker ends with
/// the image, and `what` are words for the shell.
fn cargo(root: &Path, distribution: Distribution, more: &[&str], what: &str) -> Result<(), String> {
    let mut command = inside(root);
    command.args(["--volume", &format!("plumora-target-{}:/target", distribution.name)]).args([
        "--volume",
        "plumora-registry:/opt/cargo/registry",
        "--env",
        "CARGO_TARGET_DIR=/target",
        "--env",
        &format!("PROJECT={}", root.display()),
    ]);
    run(command.args(more).args(["sh", "-c", &format!("{FORGET_OTHERS} && {what}")]))
}

/// Where `programs` puts those for this distribution.
pub fn folder_of_programs(root: &Path, distribution: Distribution) -> PathBuf {
    made(root).join("programs").join(distribution.base().name)
}

/// Builds the programs in Rust. Nearly all distributions take the same ones.
pub fn programs(root: &Path, base: Distribution) -> Result<(), String> {
    let image = image(root, base, "rust")?;
    let folder = folder_of_programs(root, base);
    empty(&folder)?;
    let build = "cargo build --quiet --release --locked --workspace --exclude plumora-dev && \
                 find /target/release -maxdepth 1 -name 'plumora*' -type f -executable -exec cp {} /out/ \\; && \
                 sh package/glibc.sh /out/*";
    cargo(root, base, &["--volume", &format!("{}:/out", folder.display()), &image], build)
}

/// Runs the tests, and compares our copy of the protocol with that of the locked Luminus, which has tests of its own.
pub fn test(root: &Path, distribution: Distribution) -> Result<(), String> {
    let image = image(root, distribution, "rust")?;
    let tests = "cmp protocol/luminus-shell.xml /usr/src/luminus/protocol/luminus-shell.xml && \
                 cargo clippy --quiet --locked --workspace --all-targets -- -D warnings && \
                 cargo test --quiet --locked --workspace";
    cargo(root, distribution, &[&image], tests)
}
