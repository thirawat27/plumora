//! Runs the programs that do the work, and says which one failed.

use std::path::Path;
use std::process::Command;

pub fn run(command: &mut Command) -> Result<(), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let ended = command.status().map_err(|error| format!("cannot start {program}: {error}"))?;
    if ended.success() { Ok(()) } else { Err(format!("{program} has failed: {ended}")) }
}

/// The same for a program that says much: only the end of it is shown, and only when it fails.
pub fn quietly(command: &mut Command) -> Result<(), String> {
    const SHOWN: usize = 100;
    let program = command.get_program().to_string_lossy().into_owned();
    let ended = command.output().map_err(|error| format!("cannot start {program}: {error}"))?;
    if ended.status.success() {
        return Ok(());
    }
    let said = [ended.stdout, ended.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    let lines: Vec<&str> = said.lines().collect();
    eprintln!("{}", lines[lines.len().saturating_sub(SHOWN)..].join("\n"));
    Err(format!("{program} has failed: {}", ended.status))
}

/// What a program writes on its output, without the last line end.
pub fn output(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let ended = command.output().map_err(|error| format!("cannot start {program}: {error}"))?;
    if !ended.status.success() {
        return Err(format!("{program} has failed: {}", String::from_utf8_lossy(&ended.stderr).trim_end()));
    }
    Ok(String::from_utf8_lossy(&ended.stdout).trim_end().to_string())
}

/// An empty folder, whatever was there before.
pub fn empty(folder: &Path) -> Result<(), String> {
    let said = |error| format!("{}: {error}", folder.display());
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(said)?;
    }
    std::fs::create_dir_all(folder).map_err(said)
}
