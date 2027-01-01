//! Which crate may use which: the table in docs/PLAN.md, part 4.

use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// The crates in `crates/`, each with those that it may use.
const LAYERS: [(&str, &[&str]); 13] = [
    ("base", &[]),
    ("bus", &["base"]),
    ("search", &[]),
    ("words", &["base"]),
    ("settings", &["base", "words"]),
    ("link", &["base", "settings"]),
    ("surface", &["base"]),
    ("programs", &["base"]),
    ("busy", &["programs"]),
    ("files", &["base", "words", "programs"]),
    ("deeds", &["base", "files", "programs"]),
    ("why", &["busy", "files", "link", "words"]),
    ("look", &["base", "words", "settings", "link", "surface", "programs"]),
];

pub fn look(root: &Path) -> Result<Vec<String>, String> {
    let shared = read(&root.join("Cargo.toml"))?;
    let shared = shared.get("workspace").and_then(|it| it.get("dependencies")).and_then(Value::as_table).cloned();
    let shared = shared.unwrap_or_default();
    let mut found = Vec::new();
    for crate_folder in folders(root)? {
        let own = name(root, &crate_folder);
        if own.starts_with("crates/") && !LAYERS.iter().any(|(layer, _)| own == format!("crates/{layer}")) {
            found.push(format!("{own}: is not in the table of docs/PLAN.md"));
            continue;
        }
        for used in uses(&read(&crate_folder.join("Cargo.toml"))?, &crate_folder, root, &shared) {
            if !allowed(&own, &used) {
                found.push(format!("{own}: may not use {used}"));
            }
        }
    }
    Ok(found)
}

fn allowed(own: &str, used: &str) -> bool {
    let layer = used.strip_prefix("crates/");
    match own.split_once('/') {
        Some(("crates", own)) => {
            layer.is_some_and(|used| LAYERS.iter().any(|(name, may)| *name == own && may.contains(&used)))
        }
        Some(("services", _)) => matches!(layer, Some("base" | "bus" | "link")),
        Some(("apps", "daemon")) => layer.is_some() || used.starts_with("services/"),
        Some(("apps", _)) => layer.is_some(),
        _ => false,
    }
}

/// Every folder of the project with a crate in it, two levels down.
pub fn folders(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for kind in ["crates", "services", "apps", "tools"] {
        let Ok(entries) = fs::read_dir(root.join(kind)) else { continue };
        for entry in entries {
            let folder = entry.map_err(|error| format!("{kind}: {error}"))?.path();
            if folder.join("Cargo.toml").is_file() {
                found.push(folder);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// How the rules call a folder: `crates/base`.
pub fn name(root: &Path, folder: &Path) -> String {
    folder.strip_prefix(root).unwrap_or(folder).to_string_lossy().replace('\\', "/")
}

/// The crates of the project that a manifest names, also for its tests, its build and single systems.
fn uses(manifest: &Table, folder: &Path, root: &Path, shared: &Table) -> Vec<String> {
    let mut places = vec![manifest];
    places.extend(
        manifest.get("target").and_then(Value::as_table).into_iter().flatten().filter_map(|it| it.1.as_table()),
    );
    let mut found = Vec::new();
    for place in places {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            for (key, value) in place.get(kind).and_then(Value::as_table).into_iter().flatten() {
                let from_all = value.get("workspace").is_some();
                let (value, from) = if from_all { (shared.get(key), root) } else { (Some(value), folder) };
                if let Some(path) = value.and_then(|it| it.get("path")).and_then(Value::as_str) {
                    found.push(name(root, &plain(&from.join(path))));
                }
            }
        }
    }
    found
}

/// Without `..`, and without asking the disk.
fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        if part.as_os_str() == ".." {
            plain.pop();
        } else {
            plain.push(part);
        }
    }
    plain
}

fn read(path: &Path) -> Result<Table, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    text.parse().map_err(|error| format!("{}: {error}", path.display()))
}
