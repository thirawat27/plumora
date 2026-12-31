//! Lines that somebody types, as in a terminal.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::files::find_program;
use crate::folders::home;
use crate::start::{StartError, run};
use crate::terminal;

/// The names of all commands that a shell would find, in their order.
pub fn commands() -> Vec<String> {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    in_folders(std::env::split_paths(&folders).filter(|folder| folder.is_absolute()))
}

fn in_folders(folders: impl Iterator<Item = impl AsRef<Path>>) -> Vec<String> {
    let mut all = BTreeSet::new();
    for file in folders.filter_map(|folder| fs::read_dir(folder).ok()).flatten().flatten() {
        // Of a link the file behind it counts.
        let can_run = || fs::metadata(file.path()).is_ok_and(|it| it.is_file() && it.permissions().mode() & 0o111 != 0);
        if let Ok(name) = file.file_name().into_string()
            && !all.contains(&name)
            && can_run()
        {
            all.insert(name);
        }
    }
    all.into_iter().collect()
}

/// Whether a shell would find the first command of the line. What only a shell understands counts as found.
pub fn can_run(line: &str) -> bool {
    let Some(first) = line.split_whitespace().next() else { return false };
    let is_for_shell = first.contains(|sign: char| "=$~\"'\\`(){}|&;<>*?".contains(sign));
    const OWN: [&str; 8] = ["cd", "for", "while", "if", "exec", "export", "test", "command"];
    is_for_shell || OWN.contains(&first) || find_program(first, &home()).is_some()
}

/// Gives the line to a shell, in the home folder, and does not wait. In a terminal the shell stays afterwards, so that
/// one can read what the command has said.
pub fn run_line(line: &str, in_terminal: bool) -> Result<(), StartError> {
    let shell = |line: &str| ["sh", "-c", line].map(OsString::from).to_vec();
    if !in_terminal {
        return run(&shell(line));
    }
    let wanted = std::env::var("TERMINAL").ok();
    let before = terminal::before(wanted.as_deref(), |it| find_program(it, &home()).is_some());
    let before = before.ok_or_else(|| StartError::NoTerminal { name: line.to_string() })?;
    let mut words: Vec<OsString> = before.into_iter().map(OsString::from).collect();
    words.extend(shell(&format!("{line}\nexec \"${{SHELL:-sh}}\"")));
    run(&words)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::{can_run, in_folders};

    #[test]
    fn only_what_can_run_is_a_command() {
        let folder = std::env::temp_dir().join(format!("plumora-commands-{}", std::process::id()));
        fs::create_dir_all(folder.join("inner")).unwrap();
        for (name, mode) in [("beta", 0o755), ("alpha", 0o755), ("notes", 0o644)] {
            fs::write(folder.join(name), "").unwrap();
            fs::set_permissions(folder.join(name), fs::Permissions::from_mode(mode)).unwrap();
        }
        symlink("alpha", folder.join("gamma")).unwrap();
        symlink("nowhere", folder.join("lost")).unwrap();
        let twice = [&folder, &folder.join("missing"), &folder];
        assert_eq!(in_folders(twice.iter()), ["alpha", "beta", "gamma"]);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_line_that_a_shell_would_understand_can_run() {
        for line in ["sh", " ls -l", "/bin/sh -c x", "LANG=C date", "cd /tmp && ls", "(sleep 1)"] {
            assert!(can_run(line), "{line}");
        }
        for line in ["", "  ", "no-such-command-here", "/no/such/file -x"] {
            assert!(!can_run(line), "{line}");
        }
    }
}
