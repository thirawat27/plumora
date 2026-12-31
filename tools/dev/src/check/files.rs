//! What holds for a single file: its length, and where `unsafe` may stand.

use std::fs;
use std::path::{Path, PathBuf};

use proc_macro2::{TokenStream, TokenTree};

use super::crates::name;

const LONGEST: usize = 500;

/// Rust that may be `unsafe`: what talks to Wayland, and what calls PAM.
const UNSAFE: [&str; 2] = ["crates/surface/", "apps/lock/src/pam"];

/// The folders with code of ours.
const PLACES: [&str; 6] = ["crates", "services", "apps", "tools", "wm", "package"];

pub fn look(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for place in PLACES {
        for file in below(&root.join(place)) {
            let own = name(root, &file);
            let kind = file.extension().and_then(|it| it.to_str()).unwrap_or_default();
            if !matches!(kind, "rs" | "c" | "h" | "sh") {
                continue;
            }
            let text = fs::read_to_string(&file).map_err(|error| format!("{own}: {error}"))?;
            let lines = text.lines().count();
            // A table of data is as long as its data.
            let table = file.file_stem().is_some_and(|it| it.to_string_lossy().ends_with("_table"));
            if lines > LONGEST && !table {
                found.push(format!("{own}: has {lines} lines, more than {LONGEST}"));
            }
            if kind == "rs" && !UNSAFE.iter().any(|may| own.starts_with(may)) {
                let tokens: TokenStream = text.parse().map_err(|error| format!("{own}: {error}"))?;
                if let Some(line) = first_unsafe(tokens) {
                    found.push(format!("{own}:{line}: may not be unsafe"));
                }
            }
        }
    }
    Ok(found)
}

fn first_unsafe(tokens: TokenStream) -> Option<usize> {
    tokens.into_iter().find_map(|token| match token {
        TokenTree::Ident(word) if word == "unsafe" => Some(word.span().start().line),
        TokenTree::Group(group) => first_unsafe(group.stream()),
        _ => None,
    })
}

/// Every file in a folder and the folders in it, but not what was built there.
pub fn below(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut open = vec![folder.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if !path.is_dir() {
                files.push(path);
            } else if !matches!(entry.file_name().to_str(), Some("target" | "build")) {
                open.push(path);
            }
        }
    }
    files.sort();
    files
}
