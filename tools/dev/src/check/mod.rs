//! The rules of docs/PLAN.md for the code. Each finding says which file breaks which rule.

mod circles;
mod crates;
mod files;
mod modules;
mod paths;
mod texts;

use std::path::Path;

pub fn run(root: &Path) -> Result<(), String> {
    let found = look(root)?;
    if found.is_empty() {
        println!("The code keeps to the rules.");
        return Ok(());
    }
    Err(format!("{}\n{} of the rules in docs/PLAN.md, part 4, are broken", found.join("\n"), found.len()))
}

/// What breaks a rule in the project at `root`.
fn look(root: &Path) -> Result<Vec<String>, String> {
    let mut found = crates::look(root)?;
    found.extend(files::look(root)?);
    found.extend(modules::look(root)?);
    found.extend(texts::look(root)?);
    Ok(found)
}

#[cfg(test)]
mod tests;
