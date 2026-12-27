//! Builds the package. What is large lives on the Linux side, in `~/.cache/plumora`: NTFS seen through WSL is
//! slow and does not keep Unix permissions.

use crate::arch::Arch;
use crate::linux::{self, quote};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Programs the build needs, with their Debian packages.
const PROGRAMS: [(&str, &str); 4] =
    [("curl", "curl"), ("dpkg-deb", "dpkg"), ("mkosi", "mkosi"), ("rsvg-convert", "librsvg2-bin")];

/// Fails with the command that installs what is missing.
fn check_programs() -> Result<(), String> {
    let test = |(program, package)| format!("command -v {program} >/dev/null || echo {package}; ");
    let missing = linux::script(&PROGRAMS.map(test).concat())?;
    missing_message(&missing).map_or(Ok(()), Err)
}

/// Packages run programs of their own while they are installed. For another architecture the kernel
/// hands them to QEMU.
fn check_emulation(arch: &Arch) -> Result<(), String> {
    if arch.is_native() {
        return Ok(());
    }
    linux::script(&format!("test -e /proc/sys/fs/binfmt_misc/qemu-{}", arch.name)).map(|_| ()).map_err(|_| {
        format!(
            "programs for {} do not start here; it needs the Debian package qemu-user-binfmt, and after \
             that: sudo systemctl restart systemd-binfmt",
            arch.debian
        )
    })
}

fn missing_message(missing: &str) -> Option<String> {
    let packages: Vec<&str> = missing.split_whitespace().collect();
    if packages.is_empty() {
        return None;
    }
    let packages = packages.join(" ");
    let place = if cfg!(windows) { " in WSL" } else { "" };
    Some(format!(
        "missing Debian packages: {packages}\ninstall them{place} with:\n  \
         sudo apt install --no-install-recommends {packages}"
    ))
}

/// Builds the package for Debian.
pub fn build(arch: &'static Arch) -> Result<(), String> {
    check_programs()?;
    check_emulation(arch)?;
    let cache = arch.cache(&linux::script("printf %s \"$HOME\"")?);
    let version = env!("CARGO_PKG_VERSION");
    let file = format!("{cache}/undora-desktop_{version}_{}.deb", arch.debian);
    let part = |path: PathBuf| linux::path(&path).map(|path| quote(&path));
    let script = format!(
        r#"set -eu
cache={cache}
project={project}
mkdir -p "$cache/work" "$cache/packages"
sh "$project/labwc/build" "$cache" {mkosi}
rm -rf "$cache/root" "$cache"/undora-desktop_*.deb
sh "$project/package/collect" "$cache/root" {programs} {desktop} {sounds} {cursors} {wallpapers} "$cache/labwc/usr"
sh "$project/package/debian/build" "$cache/root" {ordered} {debian} {file}
rm -rf "$cache/root"
"#,
        cache = quote(&cache),
        project = part(project())?,
        mkosi = arch.mkosi,
        programs = part(build_command(arch)?)?,
        desktop = part(build_desktop(arch)?)?,
        sounds = part(make("sounds")?)?,
        cursors = part(make("cursors")?)?,
        wallpapers = part(make("wallpapers")?)?,
        // For dpkg only this is older than the final version: 0.2.0~rc1 comes before 0.2.0.
        ordered = version.replacen('-', "~", 1),
        debian = arch.debian,
        file = quote(&file),
    );
    execute(&script, "the package was not built")?;
    println!("built {file}");
    Ok(())
}

/// Puts everything into a folder that does not depend on the distribution, which is all but labwc.
pub fn parts(arch: &'static Arch, folder: &str) -> Result<(), String> {
    let folder = PathBuf::from(folder);
    let to = |name: &str| folder.join(name);
    std::fs::create_dir(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    copy(&build_command(arch)?.join("undora"), &to("programs/undora"))?;
    let desktop = build_desktop(arch)?;
    for name in ["undora-desktop", "libundora_icons_screen.so"] {
        copy(&desktop.join(name), &to("desktop").join(name))?;
    }
    for name in ["sounds", "cursors", "wallpapers"] {
        copy(&make(name)?, &to(name))?;
    }
    std::fs::write(to("version"), env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    println!("built {}", folder.display());
    Ok(())
}

/// Copies a file, or a folder with all that is in it.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let failed = |error| format!("{}: {error}", from.display());
    if from.is_dir() {
        for entry in from.read_dir().map_err(failed)? {
            let entry = entry.map_err(failed)?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::create_dir_all(to.parent().unwrap_or(to)).map_err(failed)?;
    std::fs::copy(from, to).map(|_| ()).map_err(failed)
}

fn execute(script: &str, failure: &str) -> Result<(), String> {
    let status = linux::command("sh")
        .args(["-c", script])
        .stdin(Stdio::null())
        .status()
        .map_err(|error| format!("cannot start the build: {error}"))?;
    if status.success() { Ok(()) } else { Err(failure.to_string()) }
}

/// Set while this program stands in for the linker of cargo, to the target of zig.
pub const LINKING: &str = "UNDORA_LINKING";

/// The cargo of rustup, which chooses one toolchain for everything below it. Without that,
/// the file rust-toolchain.toml in some packages makes rustup change the toolchain during a build.
fn cargo() -> std::process::Command {
    std::process::Command::new("cargo")
}

pub fn unit_tests(arch: &Arch) -> Result<(), String> {
    let target = arch.target();
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    // The quotes of a literal string in TOML: a backslash of Windows stands for itself.
    let runner = format!("target.{target}.runner = ['{}', 'exec']", this.display());
    let status = cargo()
        .args(["test", "--quiet", "--target", &target, "--config", &runner])
        .args(["--package", "undora", "--package", "undora-shared"])
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(()) } else { Err("the tests did not pass".to_string()) }
}

/// Builds the desktop and returns its folder. Zig links it, because it knows the glibc of every
/// version on every system.
fn build_desktop(arch: &Arch) -> Result<PathBuf, String> {
    let this = std::env::current_exe().map_err(|error| error.to_string())?;
    let folder = project().join("target");
    let target = arch.desktop_target();
    let status = cargo()
        .args([
            "build",
            "--release",
            "--target",
            &target,
            "--package",
            "undora-desktop",
            "--package",
            "undora-icons-screen",
            "--target-dir",
        ])
        .arg(&folder)
        .current_dir(project())
        .env(arch.linker_variable(), this)
        .env(LINKING, arch.glibc())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!("the desktop did not build; it needs zig, and: rustup target add {target}"));
    }
    Ok(folder.join(target).join("release"))
}

/// Rust asks the linker for ARM64 to avoid an error of the processor Cortex-A53, but zig refuses that.
const REFUSED: &str = "--fix-cortex-a53-843419";

/// The arguments of cargo without what zig refuses, also in the file that holds them if they are long.
fn accepted(arguments: &[String]) -> Result<Vec<&String>, String> {
    for file in arguments.iter().filter_map(|argument| argument.strip_prefix('@')) {
        let failed = |error| format!("{file}: {error}");
        let text = std::fs::read_to_string(file).map_err(failed)?;
        if text.contains(REFUSED) {
            let lines: Vec<&str> = text.lines().filter(|line| !line.contains(REFUSED)).collect();
            std::fs::write(file, lines.join("\n")).map_err(failed)?;
        }
    }
    Ok(arguments.iter().filter(|argument| !argument.ends_with(REFUSED)).collect())
}

/// Links as cargo asks, with zig.
pub fn link(target: &str, arguments: &[String]) -> Result<(), String> {
    let status = std::process::Command::new("zig")
        .args(["cc", "-target", target])
        .args(accepted(arguments)?)
        .status()
        .map_err(|error| format!("cannot start zig: {error}"))?;
    if status.success() { Ok(()) } else { Err("zig could not link the program".to_string()) }
}

/// Makes the sounds or the pointers from code and returns their folder.
fn make(what: &str) -> Result<PathBuf, String> {
    let folder = project().join("target").join(what);
    let status = cargo()
        .args(["run", "--quiet", "--release", "--package", &format!("undora-{what}"), "--"])
        .arg(&folder)
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if status.success() { Ok(folder) } else { Err(format!("the {what} were not made")) }
}

/// Builds the command `undora` and returns its folder.
fn build_command(arch: &Arch) -> Result<PathBuf, String> {
    let target = arch.target();
    let status = cargo()
        .args(["build", "--release", "--target", &target])
        .args(["--package", "undora", "--target-dir"])
        .arg(project().join("target"))
        .current_dir(project())
        .status()
        .map_err(|error| format!("cannot start cargo: {error}"))?;
    if !status.success() {
        return Err(format!(
            "the command did not build; the target is added with: rustup target add {target}"
        ));
    }
    Ok(project().join("target").join(target).join("release"))
}

pub fn project() -> PathBuf {
    // Not `canonicalize`: zig cannot read the paths with `\\?\` that it makes on Windows.
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_programs_come_with_the_command_that_installs_them() {
        assert_eq!(missing_message("\n"), None);
        let message = missing_message("mkosi\ncurl").unwrap();
        assert!(message.contains("apt install --no-install-recommends mkosi curl"));
    }

    #[test]
    fn a_folder_is_copied_with_all_that_is_in_it() {
        let folder = std::env::temp_dir().join(format!("plumora-copy-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("a/b")).unwrap();
        std::fs::write(folder.join("a/b/c"), "text").unwrap();
        copy(&folder.join("a"), &folder.join("d/e")).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("d/e/b/c")).unwrap(), "text");
        assert!(copy(&folder.join("no"), &folder.join("d")).unwrap_err().contains("no: "));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn zig_does_not_get_what_it_refuses() {
        let file = std::env::temp_dir().join(format!("undora-link-{}", std::process::id()));
        std::fs::write(&file, "-o\n-Wl,--fix-cortex-a53-843419\na b.o\n").unwrap();
        let words = ["-lc", "-Wl,--fix-cortex-a53-843419", &format!("@{}", file.display())];
        let words = words.map(str::to_string);
        let kept = accepted(&words).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(kept, [&words[0], &words[2]]);
        assert_eq!(text, "-o\na b.o");
    }
}
